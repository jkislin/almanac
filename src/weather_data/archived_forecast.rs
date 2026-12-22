//! A genuine forecast issued before the selected date, from Iowa State's archive of NWS MOS.

use super::FetchResult;
use crate::catalog::Station;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Timelike, Utc};
use chrono_tz::Tz;
use serde::Deserialize;

// IEM's GFS MOS archive starts December 16, 2003. We ask for the prior day's run.
pub(crate) fn supports(date: NaiveDate) -> bool {
    date >= NaiveDate::from_ymd_opt(2003, 12, 17).expect("valid archive start date")
}

pub(crate) struct ArchivedForecast {
    pub(crate) date: NaiveDate,
    pub(crate) run: DateTime<Utc>,
    pub(crate) high_c: Option<f64>,
    pub(crate) morning_low_c: Option<f64>,
    pub(crate) source_url: String,
}

pub(super) fn fetch(
    agent: &ureq::Agent,
    station: &Station,
    date: NaiveDate,
    zone: Tz,
) -> FetchResult<Option<ArchivedForecast>> {
    let run = date
        .pred_opt()
        .and_then(|date| date.and_hms_opt(12, 0, 0))
        .ok_or("invalid date for the archived forecast")?
        .and_utc();
    // IEM documents the explicit model runtime, in UTC, for an archived run.
    let url = format!(
        "https://mesonet.agron.iastate.edu/api/1/mos.json?station={}&model=GFS&runtime={}T12%3A00Z",
        station.nws_id,
        run.date_naive()
    );
    let mut response = agent
        .get(&url)
        .header("Accept", "application/json")
        .call()?;
    parse(
        response.body_mut().with_config().limit(256 * 1024).reader(),
        station,
        date,
        zone,
        run,
        url,
    )
}

#[derive(Deserialize)]
struct Response {
    data: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    station: String,
    model: String,
    runtime_utc: String,
    ftime_utc: String,
    n_x: Option<f64>,
}

pub(super) fn parse(
    reader: impl std::io::Read,
    station: &Station,
    date: NaiveDate,
    zone: Tz,
    run: DateTime<Utc>,
    source_url: String,
) -> FetchResult<Option<ArchivedForecast>> {
    if run.with_timezone(&zone).date_naive() >= date {
        return Err("the archived forecast must be from before the selected local day".into());
    }
    let Response { data } = serde_json::from_reader(reader)?;
    let mut high_c = None;
    let mut morning_low_c = None;
    for row in data {
        if row.station != station.nws_id
            || row.model != "GFS"
            || utc_timestamp(&row.runtime_utc)? != run
        {
            return Err(
                "the archive returned a different station or forecast run than requested".into(),
            );
        }
        let valid = utc_timestamp(&row.ftime_utc)?;
        if valid <= run || valid.with_timezone(&zone).date_naive() != date {
            continue;
        }
        let Some(celsius) = row
            .n_x
            .map(|f| (f - 32.0) / 1.8)
            .filter(|c| (-100.0..=70.0).contains(c))
        else {
            continue;
        };
        // MAV N/X uses 12Z for the overnight minimum and 00Z for the daytime maximum
        // for the U.S. pilot stations. 00Z is still the previous evening at these sites.
        match valid.hour() {
            0 => high_c = Some(celsius),
            12 => morning_low_c = Some(celsius),
            _ => {}
        }
    }
    Ok(
        (high_c.is_some() || morning_low_c.is_some()).then_some(ArchivedForecast {
            date,
            run,
            high_c,
            morning_low_c,
            source_url,
        }),
    )
}

fn utc_timestamp(text: &str) -> Result<DateTime<Utc>, chrono::ParseError> {
    // IEM's *_utc fields are UTC ISO timestamps without an offset suffix.
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").map(|time| time.and_utc())
}
