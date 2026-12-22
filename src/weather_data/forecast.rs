//! The NWS point forecast, kept separate from observed daily data.

use super::FetchResult;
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

pub(crate) struct Forecast {
    pub(crate) issued_at: DateTime<Utc>,
    days: BTreeMap<NaiveDate, ForecastDay>,
}

impl Forecast {
    pub(crate) fn day(&self, date: NaiveDate, today: NaiveDate) -> Option<ForecastDay> {
        // A forecast cached in this session must not fill a past gap after midnight.
        if date < today || date - today > FORECAST_DAYS {
            return None;
        }
        self.days.get(&date).copied()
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
    Ok(Forecast { issued_at, days })
}
