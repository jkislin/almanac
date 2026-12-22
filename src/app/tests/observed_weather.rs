//! Exercises the real-data dashboard with NOAA/NWS response fixtures, without HTTP.

use super::harness::UiTest;
use crate::{archive::DataMode, catalog};
use chrono::{NaiveDate, TimeDelta};

const DAILY: &str = "STATION,DATE,PRCP,PRCP_ATTRIBUTES,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES\n\
USW00024233,1998-08-16,3.8,\",,W,2400\",19.0,\",,W\",11.0,\",,W\"\n\
USW00024233,2016-08-16,,,22.0,\",,W\",14.0,\",,W\"\n\
USW00024233,2025-08-16,0.0,\"T,,W,2400\",23.3,\",,W\",15.0,\",,W\"\n";
const LATEST: &str = r#"{"properties":{"timestamp":"2026-08-17T01:35:00+00:00","temperature":{"unitCode":"wmoUnit:degC","value":16.1}}}"#;

fn open_seattle() -> UiTest {
    let mut ui = UiTest::new(1280.0, 1000.0);
    let station = catalog::search("Seattle", DataMode::Real)[0]
        .station()
        .unwrap();
    let yesterday = NaiveDate::from_ymd_opt(2026, 8, 15).unwrap();
    ui.app
        .weather
        .load_fixture(station, DAILY, LATEST, yesterday);
    ui.click("Seattle");
    ui
}

#[test]
fn shows_the_live_station_temperature_separately_from_cited_daily_history() {
    let mut ui = open_seattle();
    assert!(ui.find("Latest observation").is_some());
    assert!(ui.find("61°F").is_some());
    assert!(ui.find("Observed Aug 16, 6:35 PM PDT").is_some());
    assert!(ui.find("NWS station observations").is_some());
    assert!(ui
        .find("· Seattle–Tacoma International Airport (KSEA)")
        .is_some());
    assert!(ui.find("Today vs average").is_none());
    assert!(ui.find("August 16 · 3 archive instances").is_some());
    assert!(ui
        .find("· Seattle–Tacoma International Airport (USW00024233)")
        .is_some());

    ui.click("Last year");
    assert!(ui.find("August 16, 2025").is_some());
    assert!(ui.find("This day vs average").is_some());
    assert!(ui.find("Latest observation").is_none());
    assert!(ui.find("74°F").is_some());
    assert!(ui.find("NOAA/NCEI GHCN-Daily").is_some());
    assert!(ui
        .find("· Seattle–Tacoma International Airport (USW00024233)")
        .is_some());

    ui.click("Today");
    ui.now += TimeDelta::hours(3);
    ui.frame(vec![], eframe::egui::Modifiers::NONE);
    assert!(ui
        .find("This observation is more than two hours old.")
        .is_some());
}

#[test]
fn switching_cities_does_not_show_the_previous_stations_measurements() {
    let mut ui = open_seattle();
    ui.search_for("Miami");
    ui.key(eframe::egui::Key::Enter, eframe::egui::Modifiers::NONE);
    assert!(ui.find("Unavailable").is_some());
    assert!(ui
        .find("The latest station temperature is unavailable.")
        .is_some());
    assert!(ui.find("61°F").is_none());
    assert!(ui
        .find("· Seattle–Tacoma International Airport (KSEA)")
        .is_none());
}
