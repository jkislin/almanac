//! RCC ACIS daily observations: exact-station recent reports and the historical ThreadEx series.

use super::{bounded_body, FetchResult, SMALL_JSON_LIMIT};
use crate::{
    archive::{DailyArchive, Weather, FIRST_DATE},
    catalog::{Station, ThreadExSeries},
};
use chrono::{NaiveDate, TimeDelta};
use serde::Deserialize;
use std::{collections::BTreeMap, ops::RangeInclusive};

pub(super) const RECENT_DAYS: TimeDelta = TimeDelta::days(60);
const STATION_DATA_URL: &str = "https://data.rcc-acis.org/StnData";
const AREA_JSON_LIMIT: u64 = 2 * 1024 * 1024;

pub(super) type AreaArchive = BTreeMap<NaiveDate, AreaReport>;

pub(crate) struct AreaReport {
    pub(crate) weather: Weather,
    high_site: Option<String>,
    low_site: Option<String>,
}

impl AreaReport {
    pub(crate) fn temperature_sites(&self) -> impl Iterator<Item = &str> {
        let high = self
            .high_site
            .as_deref()
            .filter(|id| !id.is_empty())
            .map(site_name);
        let low = self
            .low_site
            .as_deref()
            .filter(|id| !id.is_empty())
            .map(site_name);
        high.into_iter()
            .chain(low.filter(|&site| Some(site) != high))
    }
}

fn site_name(id: &str) -> &str {
    match id {
        "306459" | "USC00306459" => "Paul Smiths",
        "303102" | "USC00303102" => "Gabriels",
        "306957" | "USC00306957" => "Ray Brook",
        "307472" | "USC00307472" => "Saranac Lake village",
        id => id,
    }
}

pub(super) fn fetch(
    agent: &ureq::Agent,
    station: &Station,
    today: NaiveDate,
) -> FetchResult<DailyArchive> {
    let id = format!("{} 6", station.ghcn_id); // Type 6 is an exact GHCN station ID.
    let dates = recent_dates(station, today);
    let reader = daily_response(agent, &id, &dates, "f", SMALL_JSON_LIMIT)?;
    parse(reader, station, today)
}

pub(super) fn fetch_area(agent: &ureq::Agent, series: ThreadExSeries) -> FetchResult<AreaArchive> {
    fetch_area_range(agent, series, area_dates(series))
}

pub(super) fn fetch_area_range(
    agent: &ureq::Agent,
    series: ThreadExSeries,
    dates: RangeInclusive<NaiveDate>,
) -> FetchResult<AreaArchive> {
    let reader = daily_response(agent, series.id, &dates, "f,i", AREA_JSON_LIMIT)?;
    parse_area_range(reader, series, dates)
}

fn recent_dates(station: &Station, today: NaiveDate) -> RangeInclusive<NaiveDate> {
    // Don't substitute an incomplete day for a full daily observation.
    (today - RECENT_DAYS).max(station.archive_start())..=(today - TimeDelta::days(1))
}

fn area_dates(series: ThreadExSeries) -> RangeInclusive<NaiveDate> {
    FIRST_DATE
        ..=series
            .station_start
            .pred_opt()
            .expect("valid ThreadEx end date")
}

fn daily_response(
    agent: &ureq::Agent,
    id: &str,
    dates: &RangeInclusive<NaiveDate>,
    add: &str,
    limit: u64,
) -> FetchResult<ureq::BodyReader<'static>> {
    let params = serde_json::json!({
        "sid": id,
        "sdate": dates.start().to_string(),
        "edate": dates.end().to_string(),
        "meta": ["sids"],
        "elems": [
            { "name": "maxt", "add": add },
            { "name": "mint", "add": add },
            { "name": "pcpn", "add": add }
        ]
    });
    let request = agent
        .get(STATION_DATA_URL)
        .header("Accept", "application/json")
        .query("params", params.to_string());
    bounded_body(request, limit)
}

#[derive(Deserialize)]
struct Metadata {
    sids: Vec<String>,
}

/// A reported value, its flag (`f`), and the contributing station if requested (`i`).
#[derive(Deserialize)]
struct Value(String, String, #[serde(default)] Option<String>);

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
    parse_days(
        reader,
        &format!("{} 6", station.ghcn_id),
        recent_dates(station, today),
        |weather, _, _| weather,
    )
}

#[cfg(test)]
pub(super) fn parse_area(
    reader: impl std::io::Read,
    series: ThreadExSeries,
) -> FetchResult<AreaArchive> {
    parse_area_range(reader, series, area_dates(series))
}

fn parse_area_range(
    reader: impl std::io::Read,
    series: ThreadExSeries,
    dates: RangeInclusive<NaiveDate>,
) -> FetchResult<AreaArchive> {
    parse_days(reader, series.id, dates, |weather, high, low| AreaReport {
        weather,
        high_site: high,
        low_site: low,
    })
}

fn parse_days<T>(
    reader: impl std::io::Read,
    id: &str,
    dates: RangeInclusive<NaiveDate>,
    report: impl Fn(Weather, Option<String>, Option<String>) -> T,
) -> FetchResult<BTreeMap<NaiveDate, T>> {
    let (meta, data) = match serde_json::from_reader(reader)? {
        Response::Data { meta, data } => (meta, data),
        Response::Error { error } => return Err(format!("RCC ACIS: {error}").into()),
    };
    if !meta.sids.iter().any(|sid| sid == id) {
        return Err("ACIS returned a different station than requested".into());
    }

    let mut archive = BTreeMap::new();
    for (date, high, low, precipitation) in data {
        let date = NaiveDate::parse_from_str(&date, "%Y-%m-%d")?;
        if !dates.contains(&date) {
            continue;
        }
        let (Some(high_c), Some(low_c)) = (high.celsius(), low.celsius()) else {
            continue;
        };
        if high_c >= low_c {
            let weather = Weather {
                high_c,
                low_c,
                precip_mm: precipitation.millimeters(),
            };
            archive.insert(date, report(weather, high.2, low.2));
        }
    }
    Ok(archive)
}
