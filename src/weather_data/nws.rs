//! National Weather Service station observations. These never enter the daily archive.

use super::{FetchResult, Observation, SMALL_JSON_LIMIT, bounded_body, usable_celsius};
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
    let request = agent
        .get(observation_url(station))
        .header("Accept", "application/geo+json");
    let reader = bounded_body(request, SMALL_JSON_LIMIT)?;
    parse(reader, station.nws_id, Utc::now())
}

#[derive(Deserialize)]
struct Report {
    properties: Properties,
}

#[derive(Deserialize)]
struct Properties {
    #[serde(rename = "stationId")]
    station_id: Option<String>,
    station: Option<String>,
    timestamp: String,
    temperature: Option<Temperature>,
}

#[derive(Deserialize)]
struct Temperature {
    #[serde(rename = "unitCode")]
    unit: String,
    value: Option<f64>,
}

pub(super) fn parse(
    reader: impl std::io::Read,
    station_id: &str,
    received_at: DateTime<Utc>,
) -> FetchResult<Observation> {
    let Report { properties } = serde_json::from_reader(reader)?;
    // Older responses may have the station URL but not the stationId field.
    let station_from_url = properties
        .station
        .as_deref()
        .and_then(|url| url.strip_prefix("https://api.weather.gov/stations/"));
    if properties.station_id.as_deref().or(station_from_url) != Some(station_id)
        || station_from_url.is_some_and(|id| id != station_id)
    {
        return Err("NWS returned a different or unidentified observing station".into());
    }
    let reported_at = DateTime::parse_from_rfc3339(&properties.timestamp)?.with_timezone(&Utc);
    if reported_at > received_at {
        return Err("NWS observation is dated in the future".into());
    }
    let temperature_c = properties
        .temperature
        .filter(|temperature| temperature.unit == "wmoUnit:degC")
        .and_then(|temperature| temperature.value)
        .and_then(usable_celsius)
        .ok_or("NWS did not provide a usable station temperature")?;
    Ok(Observation {
        reported_at,
        temperature_c,
    })
}
