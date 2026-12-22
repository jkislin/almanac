//! National Weather Service station observations. These never enter the daily archive.

use super::{FetchResult, Observation};
use crate::catalog::Station;
use chrono::{DateTime, Utc};
use serde::Deserialize;

pub(crate) fn observation_url(station: &Station) -> String {
    format!(
        "https://api.weather.gov/stations/{}/observations/latest?require_qc=true",
        station.nws_id
    )
}

pub(super) fn fetch(agent: &ureq::Agent, station: &Station) -> FetchResult<Observation> {
    let mut response = agent
        .get(observation_url(station))
        .header("Accept", "application/geo+json")
        .call()?;
    parse(response.body_mut().with_config().limit(256 * 1024).reader())
}

#[derive(Deserialize)]
struct Report {
    properties: Properties,
}

#[derive(Deserialize)]
struct Properties {
    timestamp: String,
    temperature: Option<Temperature>,
}

#[derive(Deserialize)]
struct Temperature {
    #[serde(rename = "unitCode")]
    unit: String,
    value: Option<f64>,
}

pub(super) fn parse(reader: impl std::io::Read) -> FetchResult<Observation> {
    let Report { properties } = serde_json::from_reader(reader)?;
    let reported_at = DateTime::parse_from_rfc3339(&properties.timestamp)?.with_timezone(&Utc);
    let temperature_c = properties
        .temperature
        .filter(|temperature| temperature.unit == "wmoUnit:degC")
        .and_then(|temperature| temperature.value)
        .filter(|value| (-100.0..=70.0).contains(value))
        .ok_or("NWS did not provide a usable station temperature")?;
    Ok(Observation {
        reported_at,
        temperature_c,
    })
}
