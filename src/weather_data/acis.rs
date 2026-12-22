//! Recent, potentially preliminary station observations from RCC ACIS (used by NOAA NOWData).

use super::FetchResult;
use crate::{
    archive::{DailyArchive, Weather},
    catalog::Station,
};
use chrono::{NaiveDate, TimeDelta};
use serde::Deserialize;

pub(super) const RECENT_DAYS: TimeDelta = TimeDelta::days(60);
const STATION_DATA_URL: &str = "https://data.rcc-acis.org/StnData";

pub(super) fn fetch(
    agent: &ureq::Agent,
    station: &Station,
    today: NaiveDate,
) -> FetchResult<DailyArchive> {
    let start = (today - RECENT_DAYS).to_string();
    let end = today.to_string();
    let params = serde_json::json!({
        // Type 6 is an exact GHCN station ID, not a city-wide ThreadEx series.
        "sid": format!("{} 6", station.ghcn_id),
        "sdate": start,
        "edate": end,
        "meta": ["sids"],
        "elems": [
            { "name": "maxt", "add": "f" },
            { "name": "mint", "add": "f" },
            { "name": "pcpn", "add": "f" }
        ]
    });
    let mut response = agent
        .get(STATION_DATA_URL)
        .header("Accept", "application/json")
        .query("params", params.to_string())
        .call()?;
    parse(
        response.body_mut().with_config().limit(256 * 1024).reader(),
        station,
        today,
    )
}

#[derive(Deserialize)]
struct Metadata {
    sids: Vec<String>,
}

/// With `add: f`, each daily value is a pair of the reported value and its flag.
#[derive(Deserialize)]
struct Value(String, String);

impl Value {
    fn number(&self) -> Option<f64> {
        if !self.1.trim().is_empty() {
            return None;
        }
        self.0.parse::<f64>().ok().filter(|value| value.is_finite())
    }

    fn celsius(&self) -> Option<f64> {
        self.number()
            .map(|fahrenheit| (fahrenheit - 32.0) / 1.8)
            .filter(|value| (-100.0..=70.0).contains(value))
    }

    fn millimeters(&self) -> Option<f64> {
        if self.0 == "T" || self.1.trim() == "T" {
            return Some(0.0); // Trace, at the display's precision.
        }
        self.number()
            .filter(|&value| value >= 0.0)
            .map(|inches| inches * 25.4)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Response {
    Data {
        meta: Metadata,
        data: Vec<(String, Value, Value, Value)>,
    },
    Error {
        error: String,
    },
}

pub(super) fn parse(
    reader: impl std::io::Read,
    station: &Station,
    today: NaiveDate,
) -> FetchResult<DailyArchive> {
    let (meta, data) = match serde_json::from_reader(reader)? {
        Response::Data { meta, data } => (meta, data),
        Response::Error { error } => return Err(format!("RCC ACIS: {error}").into()),
    };
    let station_id = format!("{} 6", station.ghcn_id);
    if !meta.sids.contains(&station_id) {
        return Err("ACIS returned a different station than requested".into());
    }

    let mut archive = DailyArchive::new();
    for (date, high, low, precipitation) in data {
        let date = NaiveDate::parse_from_str(&date, "%Y-%m-%d")?;
        // Don't substitute an incomplete day for a full daily observation.
        if date >= today || date < today - RECENT_DAYS {
            continue;
        }
        let (Some(high_c), Some(low_c)) = (high.celsius(), low.celsius()) else {
            continue;
        };
        if high_c >= low_c {
            archive.insert(
                date,
                Weather {
                    high_c,
                    low_c,
                    precip_mm: precipitation.millimeters(),
                },
            );
        }
    }
    Ok(archive)
}
