//! Opening cities and moving around the archive.

use super::harness::UiTest;
use crate::archive::Units;
use chrono::{Datelike, NaiveDate};
use eframe::egui::{lerp, pos2, Key, Modifiers};

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn gui_searches_from_the_masthead_and_jumps_to_the_same_day() {
    let mut ui = UiTest::new(1280.0, 810.0);
    assert!(ui.find("Alnomac").is_some());
    assert!(ui.find("Explore the map").is_some());
    assert!(ui.find("LOCATION ATLAS").is_none());
    assert!(ui.app.selection.is_none());

    ui.click("Seattle");
    assert_eq!(ui.selected().place().id, "sea");
    assert!(ui.selected().is_today());
    assert!(ui.find("Today vs average").is_some());

    ui.click("10 years ago");
    assert_eq!(ui.selected().date(), date(2016, 8, 16));
    ui.click("Last year");
    assert_eq!(ui.selected().date(), date(2025, 8, 16));
    ui.click("Today");
    assert!(ui.selected().is_today());
    ui.click("2026");
    ui.click("1980");
    assert_eq!(ui.selected().date(), date(1980, 8, 16));

    ui.search_for("Portland");
    assert!(ui.find("Portland, Maine, United States").is_some());
    ui.key(Key::ArrowDown, Modifiers::NONE);
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place().id, "pwm");
    assert!(ui.selected().is_today());
}

#[test]
fn the_page_header_shows_the_city_beside_its_region_and_only_the_date() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    let city = ui.find("Seattle").unwrap();
    let region = ui.find("WASHINGTON, UNITED STATES").unwrap();
    let date = ui.find("August 16, 2026").unwrap();
    assert!(city.x < region.x && region.x < date.x);
    assert!((region.y - city.y).abs() < 10.0);
    assert!(ui.find("Today at this location").is_none());

    ui.click("10 years ago");
    let date = ui.selected().date();
    assert!(ui.find(&date.format("%B %-d, %Y").to_string()).is_some());
    assert!(ui
        .find(&format!("{} instance", date.format("%A")))
        .is_none());
}

#[test]
fn a_long_region_wraps_below_its_city_in_a_narrow_window() {
    let mut ui = UiTest::new(440.0, 560.0);
    ui.search_for("Washington DC");
    ui.key(Key::Enter, Modifiers::NONE);

    let city = ui.find("Washington").unwrap();
    let region = ui.find("DISTRICT OF COLUMBIA, UNITED STATES").unwrap();
    let date = ui.find("August 16, 2026").unwrap();
    assert!((0.0..45.0).contains(&(region.y - city.y)));
    assert!(region.y < date.y);
}

#[test]
fn calendar_picker_and_year_arrows_keep_february_29() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    ui.click("Aug");
    ui.click("Feb");
    ui.click("16");
    ui.click("29");
    assert_eq!(ui.selected().date(), date(2024, 2, 29));

    ui.click("Last year");
    assert_eq!(ui.selected().date().year(), 2024);
    ui.click("‹");
    assert_eq!(ui.selected().date(), date(2020, 2, 29));
    ui.click("›");
    assert_eq!(ui.selected().date().year(), 2024);
    ui.click("2024");
    ui.click("2016");
    assert_eq!(ui.selected().date(), date(2016, 2, 29));

    // Years without a February 29 get no marker, so clicking where 2017 would be does nothing.
    ui.click("Temperature history ↓");
    let count = ui.selected().history().instances().len();
    assert!(ui
        .find(&format!("February 29 · {count} archive instances"))
        .is_some());
    let first_label = ui.find("1980").unwrap();
    let last_label = ui.find("2024").unwrap();
    let year_2017_x = lerp(
        first_label.x..=last_label.x,
        (2017.0 - 1980.0) / (2024.0 - 1980.0),
    );
    ui.click_at(pos2(year_2017_x, first_label.y - 100.0));
    assert_eq!(ui.selected().date(), date(2016, 2, 29));

    // The table keeps the non-leap year as a row, but has no instance to open.
    let heading = ui.find("Compare years for Feb 29").unwrap();
    let table = ui.background_at(heading).rect;
    let non_leap_year = ui
        .text_positions("2017")
        .find(|&at| table.contains(at))
        .unwrap();
    ui.click_at(non_leap_year);
    assert_eq!(ui.selected().date(), date(2016, 2, 29));
}

#[test]
fn map_pins_open_their_city_on_the_local_day() {
    let mut ui = UiTest::new(1280.0, 810.0);
    // Auckland's pin is the easternmost in the default world view.
    let auckland = ui
        .circles(3.1)
        .into_iter()
        .map(|pin| pin.center)
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .expect("Auckland pin");
    ui.click_at(auckland);
    assert_eq!(ui.selected().place().id, "akl");
    assert_eq!(ui.selected().date(), date(2026, 8, 17));
}

#[test]
fn clicking_the_open_citys_own_pin_keeps_the_selected_day() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    ui.click("10 years ago");
    let seattle_pin = ui.circles(8.6).first().expect("highlighted pin").center;
    ui.click_at(seattle_pin);
    assert_eq!(ui.selected().place().id, "sea");
    assert_eq!(ui.selected().date(), date(2016, 8, 16));
}

#[test]
fn masthead_stays_visible_when_the_window_is_narrow() {
    let mut ui = UiTest::new(440.0, 560.0);
    ui.key(Key::K, Modifiers::COMMAND);
    assert!(ui.find("New York, New York, United States").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert!(ui.find("Alnomac").is_some());
    assert!(ui.find("Search a demo city…").is_some());
    assert!(ui.find("SIMULATED DATA").is_some());
    assert!(ui.find("Alnomac").unwrap().y < 57.0);
    assert!(ui.find("CALENDAR DAY").is_some());

    // Home and the units keep their room in the first row; the theme switch sits under them, beside
    // the data badge.
    let toggle = ui.find_button("Switch to dark mode").expect("theme switch");
    assert!(toggle.y > ui.find("Alnomac").unwrap().y + 30.0);
    assert!(toggle.x < 440.0 - 19.0);
    assert!(ui.find("SIMULATED DATA").unwrap().x < toggle.x - 60.0);
    assert!(ui.find("°F").unwrap().x - ui.find("Home").unwrap().x > 75.0);

    ui.click("Temperature history ↓");
    assert!(ui.find("Temperature history").is_some());
    ui.click("Home");
    assert!(ui.find("Search a demo city…").is_some());
    assert!(ui.app.selection.is_none());
}

#[test]
fn home_returns_to_the_start_page_and_a_new_city_opens_today() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    ui.click("10 years ago");
    ui.click("°C");
    ui.search_for("Saranac Lake, NY");
    ui.click("Home");

    assert!(ui.app.selection.is_none());
    assert!(ui.find("Explore the map").is_some());
    assert!(ui.find("Search a demo city…").is_some());
    assert!(ui.find("Saranac Lake, New York, United States").is_none());
    assert!(ui.find("Today vs average").is_none());

    ui.search_for("Saranac Lake, NY");
    assert!(ui.find("Saranac Lake, New York, United States").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place().id, "slk");
    assert!(ui.find("44.33° N  ·  74.13° W").is_some());
    assert!(ui.selected().is_today());
    assert!(ui.app.units == Units::Metric);
}
