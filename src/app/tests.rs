//! UI tests: each drives the whole app through a virtual window, clicking what a person would click
//! and checking what was painted or which state resulted.

mod harness;

use self::harness::UiTest;
use crate::{archive::Units, theme};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{lerp, pos2, vec2, Key, Modifiers};

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn gui_searches_from_the_masthead_and_jumps_to_the_same_day() {
    let mut ui = UiTest::new(1280.0, 810.0);
    assert!(ui.find("Weather Almanac").is_some());
    assert!(ui.find("Explore the map").is_some());
    assert!(ui.app.selection.is_none());

    ui.click("Seattle");
    assert_eq!(ui.selected().place.id, "sea");
    assert_eq!(ui.selected().date(), ui.selected().today);
    assert!(ui.find("The record book").is_some());
    assert!(ui.find("10 years earlier").is_some());

    ui.click("10 years ago");
    assert_eq!(ui.selected().date(), date(2016, 8, 16));
    ui.click("Last year");
    assert_eq!(ui.selected().date(), date(2025, 8, 16));
    ui.click("Today");
    assert_eq!(ui.selected().date(), ui.selected().today);
    ui.click("2026");
    ui.click("1980");
    assert_eq!(ui.selected().date(), date(1980, 8, 16));

    ui.search_for("Portland");
    assert!(ui.find("Portland, Maine, United States").is_some());
    ui.key(Key::ArrowDown, Modifiers::NONE);
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place.id, "pwm");
    assert_eq!(ui.selected().date(), ui.selected().today);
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
    let count = ui.selected().history.editions.len();
    assert!(ui
        .find(&format!("Seattle · February 29 · {count} archive editions"))
        .is_some());
    let first_label = ui.find("1980").unwrap();
    let last_label = ui.find("2024").unwrap();
    let year_2017_x = lerp(
        first_label.x..=last_label.x,
        (2017.0 - 1980.0) / (2024.0 - 1980.0),
    );
    ui.click_at(pos2(year_2017_x, first_label.y - 100.0));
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
    assert_eq!(ui.selected().place.id, "akl");
    assert_eq!(ui.selected().date(), date(2026, 8, 17));
}

#[test]
fn clicking_the_open_citys_own_pin_keeps_the_selected_day() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    ui.click("10 years ago");
    let seattle_pin = ui.circles(8.6).first().expect("highlighted pin").center;
    ui.click_at(seattle_pin);
    assert_eq!(ui.selected().place.id, "sea");
    assert_eq!(ui.selected().date(), date(2016, 8, 16));
}

#[test]
fn masthead_stays_visible_when_the_window_is_narrow() {
    let mut ui = UiTest::new(440.0, 560.0);
    ui.key(Key::K, Modifiers::COMMAND);
    assert!(ui.find("New York, New York, United States").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert!(ui.find("Weather Almanac").is_some());
    assert!(ui.find("Search a demo city…").is_some());
    assert!(ui.find("SIMULATED DATA").is_some());
    assert!(ui.find("Weather Almanac").unwrap().y < 57.0);
    assert!(ui.find("HIGHEST DAILY LOW").is_some());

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
    assert!(ui.find("The record book").is_none());

    ui.search_for("Saranac Lake, NY");
    assert!(ui.find("Saranac Lake, New York, United States").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place.id, "slk");
    assert!(ui.find("44.33° N  ·  74.13° W").is_some());
    assert_eq!(ui.selected().date(), ui.selected().today);
    assert!(ui.app.units == Units::Metric);
}

#[test]
fn record_cards_open_the_edition_that_set_each_record() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    let records = ui.selected().history.records;
    for (label, record) in [
        ("LOWEST DAILY HIGH", records.lowest_high),
        ("HIGHEST DAILY LOW", records.highest_low),
    ] {
        let heading = ui.find(label).unwrap();
        let link = ui
            .text_positions(&format!("Set in {} ↗", record.date.year()))
            .min_by(|a, b| a.distance(heading).total_cmp(&b.distance(heading)))
            .unwrap();
        ui.click_at(link);
        assert_eq!(ui.selected().date(), record.date);
    }
}

#[test]
fn temperature_records_stay_in_vertical_pairs_at_wide_and_narrow_widths() {
    for (width, height) in [(1280.0, 810.0), (440.0, 700.0)] {
        let mut ui = UiTest::new(width, height);
        ui.click("Seattle");
        let highs = ui.find("DAILY HIGHS").unwrap();
        let lows = ui.find("DAILY LOWS").unwrap();

        // Each group lists its two records one above the other, under its own heading.
        for (group, upper, lower) in [
            (highs, "HIGHEST DAILY HIGH", "LOWEST DAILY HIGH"),
            (lows, "HIGHEST DAILY LOW", "LOWEST DAILY LOW"),
        ] {
            let upper = ui.find(upper).unwrap();
            let lower = ui.find(lower).unwrap();
            assert!(group.y < upper.y && upper.y < lower.y);
            assert!((upper.x - lower.x).abs() < 22.0);
        }
        assert!(lows.x > highs.x + 100.0);

        // The highest high and lowest low are set larger than their opposites.
        let records = ui.selected().history.records;
        for (label, leading, trailing) in [
            (
                "HIGHEST DAILY HIGH",
                records.highest_high.weather.high_c,
                records.lowest_high.weather.high_c,
            ),
            (
                "LOWEST DAILY LOW",
                records.lowest_low.weather.low_c,
                records.highest_low.weather.low_c,
            ),
        ] {
            let anchor = ui.find(label).unwrap();
            let size = |celsius| ui.font_size_near(&Units::Imperial.temp(celsius), anchor);
            assert!(size(leading) > size(trailing));
        }

        let wettest = ui.find("WETTEST DAY").unwrap();
        assert!(wettest.x > lows.x || wettest.y > ui.find("LOWEST DAILY LOW").unwrap().y);
    }
}

#[test]
fn the_day_comparison_shows_independent_high_and_low_departures() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    assert!(ui.find("Today vs average").is_some());
    ui.click("10 years ago");
    assert!(ui.find("This day vs average").is_some());

    for (button, units) in [("°F", Units::Imperial), ("°C", Units::Metric)] {
        ui.click(button);
        let selection = ui.selected();
        let weather = selection.edition.weather;
        let average = selection.history.average.unwrap();
        let blurb = |name: &str, celsius_difference: f64| {
            let degrees = units.temp_difference(celsius_difference);
            if degrees == 0 {
                format!("{name} near average")
            } else {
                let direction = if degrees > 0 { "warmer" } else { "cooler" };
                format!(
                    "{name} {}{} {direction}",
                    degrees.abs(),
                    units.degree_unit()
                )
            }
        };
        assert!(ui
            .find(&blurb("High", weather.high_c - average.high_c))
            .is_some());
        assert!(ui
            .find(&blurb("Low", weather.low_c - average.low_c))
            .is_some());
    }
}

#[test]
fn temperature_history_plots_the_selected_day_in_both_units_and_opens_a_year() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    let history = &ui.selected().history;
    let count = history.editions.len();
    let first = *history.editions.last().unwrap();
    let current = ui.selected().edition;

    ui.click("Temperature history ↓");
    assert!(ui
        .find(&format!("Seattle · August 16 · {count} archive editions"))
        .is_some());
    assert!(ui.find("Daily high").is_some());
    assert!(ui.find("Daily low").is_some());

    // Every edition has one marker on the daily-high line; hovering the first previews it.
    let high_markers: Vec<_> = ui
        .circles(2.0)
        .into_iter()
        .filter(|marker| marker.fill == theme::HOT)
        .collect();
    assert_eq!(high_markers.len(), count);
    let first_marker = high_markers
        .iter()
        .map(|marker| marker.center)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap()
        + vec2(1.0, 0.0);
    ui.hover(first_marker);
    let preview = format!(
        "Preview year: {}  ·  High {}  ·  Low {}",
        first.date.year(),
        Units::Imperial.temp(first.weather.high_c),
        Units::Imperial.temp(first.weather.low_c)
    );
    assert!(ui.find(&preview).is_some());
    assert_eq!(ui.selected().date(), current.date);

    ui.click_at(first_marker);
    assert_eq!(ui.selected().date(), first.date);

    ui.click("°C");
    let selected_reading = format!(
        "Selected year: {}  ·  High {}  ·  Low {}",
        first.date.year(),
        Units::Metric.temp(first.weather.high_c),
        Units::Metric.temp(first.weather.low_c)
    );
    assert!(ui.text_positions("°C").count() >= 2);
    assert!(ui.find(&selected_reading).is_some());

    ui.click("Back to records ↑");
    assert!(ui.find("The record book").is_some());
    ui.click("Today");
    assert_eq!(ui.selected().date(), current.date);
}
