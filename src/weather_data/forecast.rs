//! The NWS point forecast, kept separate from observed daily data.

use super::{FetchResult, Status};
use crate::catalog::Station;
use chrono::{DateTime, NaiveDate, TimeDelta, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use serde::Deserialize;
use std::collections::BTreeMap;

pub(crate) const FORECAST_DAYS: TimeDelta = TimeDelta::days(7);

pub(crate) fn forecast_url(station: &Station) -> String {
    format!(
        "https://api.weather.gov/gridpoints/{}",
        station.forecast_grid
    )
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ForecastDay {
    pub(crate) high_c: Option<f64>,
    pub(crate) overnight_low_c: Option<f64>,
}

#[derive(Clone, Copy)]
pub(crate) struct PointForecast {
    pub(crate) day: ForecastDay,
    pub(crate) issued_at: DateTime<Utc>,
    /// The other value can come from an earlier forecast if its period dropped out.
    pub(crate) earlier_issue: Option<DateTime<Utc>>,
}

pub(crate) struct Forecast {
    days: BTreeMap<NaiveDate, PointForecast>,
}

impl Forecast {
    pub(crate) fn reading(&self, date: NaiveDate) -> Option<PointForecast> {
        self.days.get(&date).copied()
    }

    pub(super) fn status(
        &self,
        date: NaiveDate,
        refresh_failed: bool,
    ) -> Status<'_, PointForecast> {
        self.days
            .get(&date)
            .map_or(Status::Unavailable, |value| Status::Ready {
                value,
                refresh_failed,
            })
    }

    /// Keep a forecast we already displayed if its date drops out of the next NWS response.
    /// Limit retention to one forecast window behind Today, not a second local archive.
    pub(super) fn retain_recent(&mut self, previous: &Self, today: NaiveDate) {
        for (&date, &reading) in &previous.days {
            if date <= today && today - date <= FORECAST_DAYS {
                self.days
                    .entry(date)
                    .and_modify(|updated| {
                        let mut retained = false;
                        if updated.day.high_c.is_none() && reading.day.high_c.is_some() {
                            updated.day.high_c = reading.day.high_c;
                            retained = true;
                        }
                        if updated.day.overnight_low_c.is_none()
                            && reading.day.overnight_low_c.is_some()
                        {
                            updated.day.overnight_low_c = reading.day.overnight_low_c;
                            retained = true;
                        }
                        if retained {
                            updated.earlier_issue =
                                Some(reading.earlier_issue.unwrap_or(reading.issued_at));
                        }
                    })
                    .or_insert(reading);
            }
        }
    }
}

pub(super) fn fetch(agent: &ureq::Agent, station: &Station, zone: Tz) -> FetchResult<Forecast> {
    let mut response = agent
        .get(forecast_url(station))
        .header("Accept", "application/geo+json")
        .call()?;
    parse(
        response
            .body_mut()
            .with_config()
            .limit(2 * 1024 * 1024)
            .reader(),
        zone,
    )
}

#[derive(Deserialize)]
struct Response {
    properties: Properties,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Properties {
    update_time: String,
    max_temperature: TemperatureLayer,
    min_temperature: TemperatureLayer,
}

#[derive(Deserialize)]
struct TemperatureLayer {
    uom: String,
    values: Vec<TemperatureValue>,
}

#[derive(Deserialize)]
struct TemperatureValue {
    #[serde(rename = "validTime")]
    valid_time: String,
    value: Option<f64>,
}

pub(super) fn parse(reader: impl std::io::Read, zone: Tz) -> FetchResult<Forecast> {
    let Response { properties } = serde_json::from_reader(reader)?;
    let issued_at = DateTime::parse_from_rfc3339(&properties.update_time)?.with_timezone(&Utc);
    let mut days = BTreeMap::<NaiveDate, ForecastDay>::new();
    add_layer(&mut days, properties.max_temperature, true, zone)?;
    add_layer(&mut days, properties.min_temperature, false, zone)?;
    let days = days
        .into_iter()
        .map(|(date, day)| {
            (
                date,
                PointForecast {
                    day,
                    issued_at,
                    earlier_issue: None,
                },
            )
        })
        .collect();
    Ok(Forecast { days })
}

fn add_layer(
    days: &mut BTreeMap<NaiveDate, ForecastDay>,
    layer: TemperatureLayer,
    high: bool,
    zone: Tz,
) -> FetchResult<()> {
    let celsius = match layer.uom.as_str() {
        "wmoUnit:degC" => |value: f64| value,
        "wmoUnit:degF" => |value: f64| (value - 32.0) / 1.8,
        _ => return Err(format!("unexpected NWS temperature unit: {}", layer.uom).into()),
    };
    for period in layer.values {
        let Some(value) = period
            .value
            .map(celsius)
            .filter(|value| (-100.0..=70.0).contains(value))
        else {
            continue;
        };
        let (start, duration) = period
            .valid_time
            .split_once('/')
            .ok_or("missing NWS forecast duration")?;
        let start = DateTime::parse_from_rfc3339(start)?.with_timezone(&Utc);
        let hours = duration_hours(duration).ok_or("unexpected NWS forecast duration")?;
        // Grid data can retain an earlier daytime maximum after the short point forecast drops it.
        // The overnight minimum belongs to the evening it starts. An initial morning fragment
        // belongs to the previous night; it is not the low for the coming evening.
        // A provider can merge consecutive equal values (e.g. PT24H). Give each forecast
        // day/night window it covers the same value, rather than losing all but the first date.
        let end = start + TimeDelta::hours(hours.min(24 * 8));
        let start_local = start.with_timezone(&zone);
        let first = if !high && start_local.hour() < 12 {
            start_local
                .date_naive()
                .pred_opt()
                .ok_or("invalid forecast date")?
        } else {
            start_local.date_naive()
        };
        let mut date = first;
        let last = end.with_timezone(&zone).date_naive();
        while date <= last {
            let next = date.succ_opt().ok_or("invalid forecast date")?;
            let at = |date: NaiveDate, hour| {
                date.and_hms_opt(hour, 0, 0)
                    .and_then(|time| zone.from_local_datetime(&time).single())
            };
            // NWS max/min grid values cover a daytime high or an overnight minimum. The
            // representative hours put morning fragments with the preceding evening and
            // ignore stray hours where day/night durations overlap on the grid.
            let reference = if high { at(date, 15) } else { at(next, 5) };
            let contains_reference = reference.is_some_and(|time| start <= time && time < end);
            if contains_reference || date == first {
                let day = days.entry(date).or_default();
                if high {
                    day.high_c = Some(day.high_c.map_or(value, |previous| previous.max(value)));
                } else {
                    day.overnight_low_c = Some(
                        day.overnight_low_c
                            .map_or(value, |previous| previous.min(value)),
                    );
                }
            }
            date = next;
        }
    }
    Ok(())
}

/// NWS grid temperature intervals use whole-hour durations, sometimes merged across days.
fn duration_hours(duration: &str) -> Option<i64> {
    let duration = duration.strip_prefix('P')?;
    let (days, time) = if let Some((days, time)) = duration.split_once('D') {
        (days.parse::<i64>().ok()?, time)
    } else {
        (0, duration)
    };
    let hours = if time.is_empty() {
        0
    } else {
        time.strip_prefix('T')?
            .strip_suffix('H')?
            .parse::<i64>()
            .ok()?
    };
    if days < 0 || hours < 0 {
        return None;
    }
    days.checked_mul(24)?
        .checked_add(hours)
        .filter(|&hours| hours > 0)
}
