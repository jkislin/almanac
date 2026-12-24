//! Small, fixed provider responses for headless dashboard and navigation tests.

use crate::{catalog, weather_data::WeatherData};
use chrono::{DateTime, TimeDelta, Utc};

const DAILY: &str = include_str!("fixtures/daily.csv");
pub(super) fn aug_16_card_title(year: i32) -> String {
    format!("Aug 16th {year} vs the average Aug 16th")
}

pub(super) fn load_history(weather: &mut WeatherData, now: DateTime<Utc>) {
    for name in ["Seattle", "New York"] {
        let place = catalog::search(name)[0];
        let yesterday = place.local_day(now).pred_opt().unwrap();
        let csv = DAILY.replace("FIXTURE", place.station.ghcn_id);
        weather.load_archive_fixture(&place.station, &csv, yesterday);
        weather.load_observation_fixture(&place.station, now - TimeDelta::minutes(25), 16.1);
    }
}
