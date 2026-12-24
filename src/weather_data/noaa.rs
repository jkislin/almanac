//! NOAA NCEI Access Data Service: completed daily station reports in metric units.

use super::{FetchResult, bounded_body, usable_celsius};
use crate::{
    archive::{DailyArchive, Weather},
    catalog::Station,
};
use chrono::NaiveDate;
use serde::Deserialize;
use std::ops::RangeInclusive;

const DAILY_SUMMARIES_URL: &str = "https://www.ncei.noaa.gov/access/services/data/v1";
const MAX_CSV_BYTES: u64 = 4 * 1024 * 1024;

pub(super) fn fetch(
    agent: &ureq::Agent,
    station: &Station,
    through: NaiveDate,
) -> FetchResult<DailyArchive> {
    fetch_range(agent, station, station.archive_start()..=through)
}

pub(super) fn fetch_range(
    agent: &ureq::Agent,
    station: &Station,
    dates: RangeInclusive<NaiveDate>,
) -> FetchResult<DailyArchive> {
    let start = dates.start().to_string();
    let end = dates.end().to_string();
    let request = agent
        .get(DAILY_SUMMARIES_URL)
        .header("Accept", "text/csv")
        .query_pairs([
            ("dataset", "daily-summaries"),
            ("stations", station.ghcn_id),
            ("startDate", &start),
            ("endDate", &end),
            ("dataTypes", "TMAX,TMIN"),
            ("units", "metric"),
            ("includeAttributes", "true"),
            ("format", "csv"),
        ]);
    parse_range(bounded_body(request, MAX_CSV_BYTES)?, station, dates)
}

#[derive(Deserialize)]
struct DailyRow {
    #[serde(rename = "STATION")]
    station: String,
    #[serde(rename = "DATE")]
    date: String,
    #[serde(rename = "TMAX")]
    high: Option<f64>,
    #[serde(rename = "TMIN")]
    low: Option<f64>,
    #[serde(rename = "TMAX_ATTRIBUTES")]
    high_flags: String,
    #[serde(rename = "TMIN_ATTRIBUTES")]
    low_flags: String,
}

#[cfg(test)]
pub(super) fn parse(
    reader: impl std::io::Read,
    station: &Station,
    through: NaiveDate,
) -> FetchResult<DailyArchive> {
    parse_range(reader, station, station.archive_start()..=through)
}

pub(super) fn parse_range(
    reader: impl std::io::Read,
    station: &Station,
    dates: RangeInclusive<NaiveDate>,
) -> FetchResult<DailyArchive> {
    let mut days = DailyArchive::new();
    let mut csv = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(reader);
    let headers = csv.headers()?;
    for required in [
        "STATION",
        "DATE",
        "TMAX",
        "TMIN",
        "TMAX_ATTRIBUTES",
        "TMIN_ATTRIBUTES",
    ] {
        if !headers.iter().any(|header| header == required) {
            return Err(format!("NCEI daily summaries are missing the {required} column").into());
        }
    }
    for row in csv.deserialize::<DailyRow>() {
        let row = row?;
        if row.station != station.ghcn_id {
            return Err("NCEI returned a different station than requested".into());
        }
        let date = NaiveDate::parse_from_str(&row.date, "%Y-%m-%d")?;
        if !dates.contains(&date) {
            continue;
        }

        let high = quality_checked(row.high, &row.high_flags);
        let low = quality_checked(row.low, &row.low_flags);
        let (Some(high_c), Some(low_c)) = (high, low) else {
            continue;
        };
        if low_c <= high_c {
            days.insert(date, Weather { high_c, low_c });
        }
    }
    Ok(days)
}

/// GHCN-D attributes are measurement, quality, source, and (where supplied) report time.
fn quality_checked(value: Option<f64>, flags: &str) -> Option<f64> {
    if flags
        .split(',')
        .nth(1)
        .is_some_and(|flag| !flag.trim().is_empty())
    {
        return None;
    }
    value.and_then(usable_celsius)
}
