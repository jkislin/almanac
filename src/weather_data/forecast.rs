//! The NWS point forecast, kept separate from observed daily data.

use super::{FetchResult, Status};
use crate::catalog::Station;
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;
use serde::Deserialize;
use std::collections::BTreeMap;

pub(crate) const FORECAST_DAYS: TimeDelta = TimeDelta::days(7);

pub(crate) fn forecast_url(station: &Station) -> String {
    format!(
        "https://api.weather.gov/gridpoints/{}/forecast",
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
                self.days.entry(date).or_insert(reading);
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
        response.body_mut().with_config().limit(256 * 1024).reader(),
        zone,
    )
}

#[derive(Deserialize)]
struct Response {
    properties: Properties,
}

#[derive(Deserialize)]
struct Properties {
    #[serde(rename = "updateTime")]
    update_time: String,
    periods: Vec<Period>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Period {
    start_time: String,
    is_daytime: bool,
    temperature: Option<f64>,
    temperature_unit: String,
}

pub(super) fn parse(reader: impl std::io::Read, zone: Tz) -> FetchResult<Forecast> {
    let Response { properties } = serde_json::from_reader(reader)?;
    let issued_at = DateTime::parse_from_rfc3339(&properties.update_time)?.with_timezone(&Utc);
    let mut days = BTreeMap::<NaiveDate, ForecastDay>::new();
    for period in properties.periods {
        let Some(temperature) = period.temperature else {
            continue;
        };
        let celsius = match period.temperature_unit.as_str() {
            "F" => (temperature - 32.0) / 1.8,
            "C" => temperature,
            _ => continue,
        };
        if !(-100.0..=70.0).contains(&celsius) {
            continue;
        }
        // Match the NWS point page: the overnight low goes with the evening the period starts,
        // not the following calendar morning. A missing part of the day stays blank.
        let date = DateTime::parse_from_rfc3339(&period.start_time)?
            .with_timezone(&zone)
            .date_naive();
        let day = days.entry(date).or_default();
        if period.is_daytime {
            day.high_c = Some(day.high_c.map_or(celsius, |high| high.max(celsius)));
        } else {
            day.overnight_low_c = Some(day.overnight_low_c.map_or(celsius, |low| low.min(celsius)));
        }
    }
    let days = days
        .into_iter()
        .map(|(date, day)| (date, PointForecast { day, issued_at }))
        .collect();
    Ok(Forecast { days })
}
