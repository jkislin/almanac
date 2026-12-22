//! UI tests: each drives the whole app through a virtual window, clicking what a person would click
//! and checking what was painted or which state resulted.

mod harness;

use self::harness::UiTest;
use crate::{archive::Units, theme::Palette};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{lerp, pos2, vec2, Color32, Key, Modifiers, Theme};
use std::collections::HashSet;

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
    assert!(ui.find("Today vs average").is_some());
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
    assert!(ui.find("CALENDAR DAY").is_some());

    // Home and the units keep their room in the first row; the theme switch sits under them, beside
    // the data badge.
    let toggle = ui.find_button("Switch to dark mode").expect("theme switch");
    assert!(toggle.y > ui.find("Weather Almanac").unwrap().y + 30.0);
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
    assert_eq!(ui.selected().place.id, "slk");
    assert!(ui.find("44.33° N  ·  74.13° W").is_some());
    assert_eq!(ui.selected().date(), ui.selected().today);
    assert!(ui.app.units == Units::Metric);
}

#[test]
fn record_cards_open_the_edition_that_set_each_record() {
    let mut ui = UiTest::tall(1280.0);
    ui.click("Seattle");
    let records = ui.selected().history.records;
    for (label, record) in [
        ("HIGHEST DAILY HIGH", records.highest_high),
        ("LOWEST DAILY LOW", records.lowest_low),
        ("LOWEST DAILY HIGH", records.lowest_high),
        ("HIGHEST DAILY LOW", records.highest_low),
        ("WETTEST DAY", records.wettest),
    ] {
        let heading = ui.find(label).unwrap();
        let link = ui
            .text_positions(&format!("Set in {} ↗", record.date.year()))
            .min_by(|a, b| a.distance(heading).total_cmp(&b.distance(heading)))
            .unwrap();
        ui.click_at(link);
        assert_eq!(ui.selected().date(), record.date, "{label}");
    }
}

#[test]
fn temperature_records_pair_the_highest_high_with_the_lowest_low() {
    for width in [1280.0, 440.0] {
        let mut ui = UiTest::tall(width);
        ui.click("Seattle");
        // A pair's heading is spelled out in a roomy box and shortened in a narrow one.
        let extremes = ui
            .find("HOTTEST DAY & COLDEST NIGHT")
            .or_else(|| ui.find("HOTTEST & COLDEST"))
            .unwrap();
        let others = ui
            .find("COOLEST DAY & WARMEST NIGHT")
            .or_else(|| ui.find("COOLEST & WARMEST"))
            .unwrap();
        let highest_high = ui.find("HIGHEST DAILY HIGH").unwrap();
        let lowest_low = ui.find("LOWEST DAILY LOW").unwrap();
        let lowest_high = ui.find("LOWEST DAILY HIGH").unwrap();
        let highest_low = ui.find("HIGHEST DAILY LOW").unwrap();

        // Highest high with lowest low, and lowest high with highest low: each pair lists its two
        // records one above the other, under its own heading, and the pairs sit side by side.
        for (heading, upper, lower) in [
            (extremes, highest_high, lowest_low),
            (others, lowest_high, highest_low),
        ] {
            assert!(heading.y < upper.y && upper.y < lower.y);
            assert!((upper.x - lower.x).abs() < 22.0);
        }
        assert!(others.x > extremes.x + 100.0);

        let wettest = ui.find("WETTEST DAY").unwrap();
        assert!(wettest.x > others.x || wettest.y > highest_low.y);
    }
}

#[test]
fn temperature_record_cards_match_in_size_but_the_second_pair_is_muted() {
    for (mode, palette) in [
        (Theme::Light, &Palette::LIGHT),
        (Theme::Dark, &Palette::DARK),
    ] {
        for width in [1280.0, 1000.0, 440.0] {
            let mut ui = UiTest::tall(width);
            ui.system_theme = Some(mode);
            ui.frame(vec![], Modifiers::NONE);
            ui.click("Seattle");
            let records = ui.selected().history.records;
            let cards = [
                ("HIGHEST DAILY HIGH", records.highest_high.weather.high_c),
                ("LOWEST DAILY LOW", records.lowest_low.weather.low_c),
                ("LOWEST DAILY HIGH", records.lowest_high.weather.high_c),
                ("HIGHEST DAILY LOW", records.highest_low.weather.low_c),
            ];
            let styles = cards.map(|(label, celsius)| {
                let at = ui.find(label).unwrap();
                let background = ui.background_at(at);
                let (size, color) =
                    ui.text_style_in(&Units::Imperial.temp(celsius), background.rect);
                (size, color, background.rect.size(), background.fill)
            });
            let (size, _, card, _) = styles[0];
            for (record_size, _, card_size, _) in styles {
                assert_eq!(record_size, size, "temperature text at {width}px");
                // The two columns can round to different pixels.
                assert!((card_size - card).length() <= 1.0, "card size at {width}px");
            }
            let [hot, cold, cool, warm] = styles.map(|(_, color, _, tint)| (color, tint));
            assert_eq!(hot, (palette.hot, palette.hot_tint));
            assert_eq!(cold, (palette.cold, palette.cold_tint));
            for (secondary, primary) in [(cool, cold), (warm, hot)] {
                assert_ne!(secondary.0, primary.0, "muted text");
                assert_ne!(secondary.1, primary.1, "muted background");
            }
        }
    }
}

#[test]
fn the_record_book_sits_right_above_the_temperature_history() {
    for width in [1280.0, 440.0] {
        let mut ui = UiTest::tall(width);
        ui.click("Seattle");
        let y = |label: &str| {
            ui.find(label)
                .unwrap_or_else(|| panic!("no {label:?} at {width}px"))
                .y
        };

        // Down the page: the date controls, the day's details and the map, then the records, then
        // the history.
        for earlier in [
            "CALENDAR DAY",
            "Today vs average",
            "Compare editions for Aug 16",
            "LOCATION ATLAS",
        ] {
            assert!(y(earlier) < y("The record book"), "{earlier} at {width}px");
        }
        assert!(y("The record book") < y("WETTEST DAY"));
        assert!(y("WETTEST DAY") < y("YEAR BY YEAR"));
        // Only the end of the last record card is left between them.
        assert!(y("YEAR BY YEAR") - y("WETTEST DAY") < 150.0, "at {width}px");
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
        .filter(|marker| marker.fill == Palette::LIGHT.hot)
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

    ui.click("Back to top ↑");
    assert!(ui.find("CALENDAR DAY").is_some());
    ui.click("Today");
    assert_eq!(ui.selected().date(), current.date);
}

#[test]
fn the_masthead_switches_between_light_and_dark_mode() {
    let mut ui = UiTest::new(1280.0, 810.0);
    assert_eq!(ui.theme(), Theme::Light);

    // The start page has the switch too, and the choice survives opening a city.
    ui.click_button("Switch to dark mode");
    assert_eq!(ui.theme(), Theme::Dark);
    assert!(ui.find_button("Switch to dark mode").is_none());
    ui.click("Seattle");
    assert_eq!(ui.theme(), Theme::Dark);

    ui.click_button("Switch to light mode");
    assert_eq!(ui.theme(), Theme::Light);
    assert!(ui.find_button("Switch to dark mode").is_some());
}

#[test]
fn the_app_follows_the_system_theme_until_the_user_chooses_one() {
    let mut ui = UiTest::new(1280.0, 810.0);
    for system in [Theme::Dark, Theme::Light, Theme::Dark] {
        ui.system_theme = Some(system);
        ui.frame(vec![], Modifiers::NONE);
        assert_eq!(ui.theme(), system);
    }

    // Once the user picks a mode, what the system says no longer matters.
    ui.click_button("Switch to light mode");
    assert_eq!(ui.theme(), Theme::Light);
    for system in [Theme::Light, Theme::Dark] {
        ui.system_theme = Some(system);
        ui.frame(vec![], Modifiers::NONE);
        assert_eq!(ui.theme(), Theme::Light);
    }
}

/// Visits the start page, the search results, a city page with a calendar menu open, and the
/// chart, collecting every color painted along the way.
fn colors_painted_on_a_tour(ui: &mut UiTest) -> HashSet<Color32> {
    let mut colors = ui.painted_colors();
    ui.search_for("Port");
    colors.extend(ui.painted_colors());
    ui.key(Key::Escape, Modifiers::NONE);
    ui.click("Seattle");
    colors.extend(ui.painted_colors());
    ui.click("Aug");
    colors.extend(ui.painted_colors());
    ui.click("Feb");
    ui.click("Temperature history ↓");
    colors.extend(ui.painted_colors());
    colors
}

#[test]
fn each_theme_paints_only_its_own_colors() {
    for (theme, own, other) in [
        (Theme::Light, &Palette::LIGHT, &Palette::DARK),
        (Theme::Dark, &Palette::DARK, &Palette::LIGHT),
    ] {
        for (width, height) in [(1280.0, 810.0), (440.0, 700.0)] {
            let mut ui = UiTest::new(width, height);
            ui.system_theme = Some(theme);
            ui.frame(vec![], Modifiers::NONE);
            let painted = colors_painted_on_a_tour(&mut ui);

            // The tour really did paint with this theme's colors...
            for color in [
                own.paper,
                own.card,
                own.ink,
                own.green,
                own.hot,
                own.map.land,
            ] {
                assert!(
                    painted.contains(&color),
                    "{theme:?} at {width}px never painted {color:?}"
                );
            }
            // ...and with none that belong only to the other theme.
            let own_colors = own.all();
            for color in other.all().into_iter().filter(|c| !own_colors.contains(c)) {
                assert!(
                    !painted.contains(&color),
                    "{theme:?} at {width}px painted {color:?}, a color of the other theme"
                );
            }
        }
    }
}
