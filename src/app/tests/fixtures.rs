//! Small, fixed provider responses for headless dashboard and navigation tests.

use crate::{catalog, weather_data::WeatherData};
use chrono::{DateTime, Utc};

const DAILY: &str = include_str!("fixtures/daily.csv");
const CURRENT: &str = r#"{"properties":{"timestamp":"2026-08-17T01:35:00Z","temperature":{"unitCode":"wmoUnit:degC","value":16.1}}}"#;

pub(super) fn load_history(weather: &mut WeatherData, now: DateTime<Utc>) {
    for name in ["Seattle", "New York"] {
        let place = catalog::search(name)[0];
        let yesterday = place.local_day(now).pred_opt().unwrap();
        let csv = DAILY.replace("FIXTURE", place.station.ghcn_id);
        weather.load_fixture(&place.station, &csv, CURRENT, yesterday);
    }
}
