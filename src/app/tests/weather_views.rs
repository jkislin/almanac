//! What the dashboard shows for a day, its records and its history.

use super::harness::UiTest;
use crate::{archive::Units, theme::Palette};
use eframe::egui::{vec2, Modifiers, Theme};

#[test]
fn record_cards_open_the_instance_that_set_each_record() {
    let mut ui = UiTest::tall(1280.0);
    ui.click("Seattle");
    let records = ui.selected().history().records;
    for (label, record) in [
        ("HIGHEST DAILY HIGH", records.highest_high),
        ("LOWEST DAILY LOW", records.lowest_low),
        ("LOWEST DAILY HIGH", records.lowest_high),
        ("HIGHEST DAILY LOW", records.highest_low),
        ("WETTEST DAY", records.wettest),
    ] {
        let heading = ui.find(label).unwrap();
        let link = ui
            .text_positions(&format!("Set in {} ↗", record.year()))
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
            let records = ui.selected().history().records;
            let cards = [
                ("HIGHEST DAILY HIGH", records.highest_high.weather.high_c),
                ("LOWEST DAILY LOW", records.lowest_low.weather.low_c),
                ("LOWEST DAILY HIGH", records.lowest_high.weather.high_c),
                ("HIGHEST DAILY LOW", records.highest_low.weather.low_c),
            ];
            let styles = cards.map(|(label, celsius)| {
                let at = ui.find(label).unwrap();
                let background = ui.background_at(at);
                let (size, color) = ui.text_style_in(
                    &Units::Imperial.format_temperature(celsius),
                    background.rect,
                );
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
        for earlier in ["CALENDAR DAY", "Today vs average", "LOCATION ATLAS"] {
            assert!(y(earlier) < y("The record book"), "{earlier} at {width}px");
        }
        assert!(y("The record book") < y("WETTEST DAY"));
        assert!(y("WETTEST DAY") < y("YEAR BY YEAR"));
        // Only the end of the last record card is left between them.
        assert!(y("YEAR BY YEAR") - y("WETTEST DAY") < 150.0, "at {width}px");
    }
}

#[test]
fn the_comparison_is_inside_the_history_card_beside_or_below_the_plot() {
    for (width, beside_plot, show_notes) in [
        (1280.0, true, false),
        (1000.0, true, false),
        (800.0, false, true),
        (440.0, false, false),
    ] {
        let mut ui = UiTest::tall(width);
        ui.click("Seattle");
        let title = ui.find("Temperature history").unwrap();
        let heading = ui.find("Compare years for Aug 16").unwrap();
        let history_card = ui.background_at(title).rect;
        let comparison_card = ui.background_at(heading).rect;
        let marker = ui
            .circles(2.0)
            .into_iter()
            .find(|circle| circle.fill == Palette::LIGHT.hot)
            .unwrap();
        let plot = ui.background_at(marker.center).rect;

        assert_ne!(comparison_card, history_card);
        assert!(history_card.contains_rect(comparison_card), "at {width}px");
        assert!(history_card.contains_rect(plot), "at {width}px");
        assert_eq!(ui.find("SAME CALENDAR DAY").is_some(), show_notes);
        if beside_plot {
            assert!(comparison_card.left() > plot.right(), "at {width}px");
            assert!(comparison_card.y_range().intersects(plot.y_range()));
        } else {
            assert!(comparison_card.top() > plot.bottom(), "at {width}px");
        }
    }
}

#[test]
fn the_year_comparison_centers_on_a_historical_year_and_opens_instances() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.click("Seattle");
    ui.click("10 years ago");
    let target = ui.selected().history().in_year(2019).unwrap().date;
    ui.click("Temperature history ↓");

    let heading = ui.find("Compare years for Aug 16").unwrap();
    let comparison = ui.background_at(heading).rect;
    let rows = ["2019", "2018", "2017", "2016", "2015", "2014", "2013"].map(|year| {
        ui.text_positions(year)
            .find(|&at| comparison.contains(at))
            .unwrap_or_else(|| panic!("missing comparison row for {year}"))
    });
    assert!(rows.windows(2).all(|pair| pair[0].y < pair[1].y));
    assert_eq!(ui.background_at(rows[3]).fill, Palette::LIGHT.mint);
    for outside in ["2020", "2012"] {
        assert!(!ui.text_positions(outside).any(|at| comparison.contains(at)));
    }
    ui.click_at(rows[0]);
    assert_eq!(ui.selected().date(), target);
    assert!(ui.find("Temperature history").is_some());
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
        let weather = selection.instance().weather;
        let average = selection.history().average().unwrap();
        let blurb = |name: &str, celsius_difference: f64| {
            let degrees = units.round_temperature_difference(celsius_difference);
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
    let instances = ui.selected().history().instances();
    let count = instances.len();
    let first = *instances.last().unwrap();
    let current = ui.selected().instance();

    ui.click("Temperature history ↓");
    assert!(ui
        .find(&format!("Seattle · August 16 · {count} archive instances"))
        .is_some());
    assert!(ui.find("Daily high").is_some());
    assert!(ui.find("Daily low").is_some());

    // Every instance has one marker on the daily-high line; hovering the first previews it.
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
        first.year(),
        Units::Imperial.format_temperature(first.weather.high_c),
        Units::Imperial.format_temperature(first.weather.low_c)
    );
    assert!(ui.find(&preview).is_some());
    assert_eq!(ui.selected().date(), current.date);

    ui.click_at(first_marker);
    assert_eq!(ui.selected().date(), first.date);

    ui.click("°C");
    let selected_reading = format!(
        "Selected year: {}  ·  High {}  ·  Low {}",
        first.year(),
        Units::Metric.format_temperature(first.weather.high_c),
        Units::Metric.format_temperature(first.weather.low_c)
    );
    assert!(ui.text_positions("°C").count() >= 2);
    assert!(ui.find(&selected_reading).is_some());

    ui.click("Back to top ↑");
    assert!(ui.find("CALENDAR DAY").is_some());
    ui.click("Today");
    assert_eq!(ui.selected().date(), current.date);
}
