//! Opening cities and moving around the archive.

use super::{fixtures::aug_16_card_title, harness::UiTest};
use crate::archive::Units;
use chrono::NaiveDate;
use eframe::egui::{Key, Modifiers, lerp, pos2};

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
    assert!(ui.find(&aug_16_card_title(2026)).is_some());

    ui.choose_year(2016);
    assert_eq!(ui.selected().date(), date(2016, 8, 16));
    ui.choose_year(2025);
    assert_eq!(ui.selected().date(), date(2025, 8, 16));
    ui.click("Today");
    assert!(ui.selected().is_today());
    ui.choose_year(1965);
    assert_eq!(ui.selected().date(), date(1965, 8, 16));

    ui.search_for("NY");
    assert!(ui.find("New York, New York, United States").is_some());
    ui.key(Key::ArrowDown, Modifiers::NONE);
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place().id, "slk");
    assert!(ui.selected().is_today());
}

#[test]
fn the_date_controls_stay_grouped_with_the_long_date() {
    for (width, height) in [(1280.0, 810.0), (750.0, 800.0), (440.0, 560.0)] {
        let mut ui = UiTest::new(width, height);
        ui.click("Seattle");
        let today = ui.find("Today").unwrap();
        let heading = ui.find("August 16th, 2026").unwrap();
        assert!((0.0..45.0).contains(&(today.y - heading.y)));
        for label in ["Aug", "16", "2026"] {
            assert!((ui.find(label).unwrap().y - today.y).abs() < 2.0);
        }
        for label in [
            "Last year",
            "10 years ago",
            "Yesterday",
            "Recent & upcoming",
            "‹ Day",
            "Day ›",
            "Temperature history ↓",
            "‹",
            "›",
        ] {
            assert!(ui.find(label).is_none(), "{label} at {width}px");
        }
        ui.choose_day(17);
        assert_eq!(ui.selected().date(), date(2026, 8, 17));
        ui.click("Today");
        assert_eq!(ui.selected().date(), date(2026, 8, 16));
    }
}

#[test]
fn the_year_menu_can_scroll_back_to_1965_in_a_small_window() {
    let mut ui = UiTest::new(440.0, 560.0);
    ui.click("Seattle");
    ui.click("2026");
    let within_menu = ui.find("2025").expect("opened year menu");
    ui.scroll_at(within_menu, -400.0);
    ui.click("1965");
    assert_eq!(ui.selected().date(), date(1965, 8, 16));
}

#[test]
fn the_page_header_shows_the_city_beside_its_region_and_an_ordinal_date() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    let city = ui.find("Seattle").unwrap();
    let region = ui.find("WASHINGTON, UNITED STATES").unwrap();
    let date = ui.find("August 16th, 2026").unwrap();
    assert!(city.x < region.x && region.x < date.x);
    assert!((region.y - city.y).abs() < 10.0);
    assert!(ui.find("Today at this location").is_none());

    ui.choose_year(2016);
    let date = ui.selected().date();
    assert!(ui.find("August 16th, 2016").is_some());
    assert!(
        ui.find(&format!("{} instance", date.format("%A")))
            .is_none()
    );
}

#[test]
fn a_long_region_wraps_below_its_city_in_a_narrow_window() {
    let mut ui = UiTest::new(440.0, 560.0);
    ui.search_for("Saranac Lake");
    ui.key(Key::Enter, Modifiers::NONE);

    let city = ui.find("Saranac Lake").unwrap();
    let region = ui.find("NEW YORK, UNITED STATES").unwrap();
    let date = ui.find("August 16th, 2026").unwrap();
    assert!((0.0..45.0).contains(&(region.y - city.y)));
    assert!(region.y < date.y);
}

#[test]
fn the_date_selector_preserves_february_29_and_skips_non_leap_years() {
    let mut ui = UiTest::with_history(1280.0, 810.0);
    ui.click("Seattle");
    ui.click("Aug");
    ui.click("Feb");
    ui.click("16");
    ui.click("29");
    assert_eq!(ui.selected().date(), date(2024, 2, 29));

    ui.click("2024");
    ui.click("2016");
    assert_eq!(ui.selected().date(), date(2016, 2, 29));

    // Years without a February 29 get no marker, so clicking where 2017 would be does nothing.
    ui.scroll_to_history();
    let count = ui.history().instance_count;
    assert!(
        ui.find(&format!("February 29 · {count} archive instances"))
            .is_some()
    );
    let first_label = ui.find("1968").unwrap();
    let last_label = ui.find("2024").unwrap();
    let year_2017_x = lerp(
        first_label.x..=last_label.x,
        (2017.0 - 1968.0) / (2024.0 - 1968.0),
    );
    ui.click_at(pos2(year_2017_x, first_label.y - 100.0));
    assert_eq!(ui.selected().date(), date(2016, 2, 29));
}

#[test]
fn map_pins_open_their_city_on_the_local_day() {
    let mut ui = UiTest::new(1280.0, 810.0);
    // At 05:00 UTC it is the 17th in New York but still the 16th in Seattle, the westernmost pin.
    ui.now += chrono::TimeDelta::hours(3);
    let seattle = ui
        .circles(3.1)
        .into_iter()
        .map(|pin| pin.center)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .expect("Seattle pin");
    ui.click_at(seattle);
    assert_eq!(ui.selected().place().id, "sea");
    assert_eq!(ui.selected().date(), date(2026, 8, 16));
}

#[test]
fn clicking_the_open_citys_own_pin_keeps_the_selected_day() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    ui.choose_year(2016);
    let seattle_pin = ui.circles(8.6).first().expect("highlighted pin").center;
    ui.click_at(seattle_pin);
    assert_eq!(ui.selected().place().id, "sea");
    assert_eq!(ui.selected().date(), date(2016, 8, 16));
}

#[test]
fn masthead_stays_visible_when_the_window_is_narrow() {
    let mut ui = UiTest::with_history(440.0, 560.0);
    ui.key(Key::K, Modifiers::COMMAND);
    assert!(ui.find("New York, New York, United States").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert!(ui.find("Alnomac").is_some());
    assert!(ui.find("Find a city…").is_some());
    assert!(ui.find("Alnomac").unwrap().y < 57.0);
    assert!(ui.find("Today").is_some());

    // Home, the units and the theme switch stay in the first row, above search.
    let toggle = ui.find_button("Switch to dark mode").expect("theme switch");
    assert!(toggle.y < 54.0);
    assert!(toggle.x < 440.0 - 19.0);
    assert!(ui.find("Find a city…").unwrap().y > toggle.y + 30.0);
    assert!(ui.find("°F").unwrap().x - ui.find("Home").unwrap().x > 75.0);

    ui.scroll_to_history();
    assert!(ui.find("Temperature history").is_some());
    ui.click("Home");
    assert!(ui.find("Find a city…").is_some());
    assert!(ui.app.selection.is_none());
}

#[test]
fn home_returns_to_the_start_page_and_a_new_city_opens_today() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    ui.choose_year(2016);
    ui.click("°C");
    ui.search_for("Saranac Lake, NY");
    ui.click("Home");

    assert!(ui.app.selection.is_none());
    assert!(ui.find("Explore the map").is_some());
    assert!(ui.find("Find a city…").is_some());
    assert!(ui.find("Saranac Lake, New York, United States").is_none());
    assert!(ui.find(&aug_16_card_title(2026)).is_none());

    ui.search_for("Saranac Lake, NY");
    assert!(ui.find("Saranac Lake, New York, United States").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place().id, "slk");
    assert!(ui.find("44.33° N  ·  74.13° W").is_some());
    assert!(ui.selected().is_today());
    assert!(ui.app.units == Units::Metric);
}
