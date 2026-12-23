//! What the dashboard shows for a day, its records and its history.

use super::harness::UiTest;
use crate::{archive::Units, theme::Palette};
use eframe::egui::{lerp, pos2, vec2, Mesh, Shape};

#[test]
fn the_location_map_shows_coordinates_in_the_footer_instead_of_a_title() {
    let mut ui = UiTest::tall_demo(1280.0);
    ui.click("Seattle");
    let coordinates = ui.find("47.61° N  ·  122.33° W").unwrap();
    let card = ui.background_at(coordinates).rect;
    let pin = ui.circles(8.6).first().unwrap().center;

    assert!(card.contains(pin) && coordinates.y > pin.y);
    assert!(card.contains(ui.find("Basemap: Natural Earth").unwrap()));
    // The title at the top of the page and the map's pin label both remain.
    assert_eq!(ui.text_positions("Seattle").count(), 2);
    assert_eq!(
        ui.text_positions("Seattle")
            .filter(|&at| card.contains(at))
            .count(),
        1
    );
}

#[test]
fn the_compact_day_card_and_map_keep_the_history_close() {
    for width in [940.0, 1000.0, 1280.0] {
        let mut ui = UiTest::tall_demo(width);
        ui.click("Seattle");
        let reading = ui.background_at(ui.find("Today vs average").unwrap()).rect;
        let map = ui
            .background_at(ui.find("47.61° N  ·  122.33° W").unwrap())
            .rect;
        assert!(ui.find("LOCATION ATLAS").is_none());
        let note = ui
            .output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.job.text.starts_with("Demo archive starts in") => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("archive note");
        let history = ui
            .background_at(ui.find("Temperature history").unwrap())
            .rect;

        assert!(reading.right() < map.left(), "at {width}px");
        assert!((reading.top() - map.top()).abs() <= 1.0, "at {width}px");
        assert!(reading.height() < 280.0, "at {width}px: {reading:?}");
        let next_section_gap = history.top() - reading.bottom().max(note.bottom());
        assert!((0.0..=30.0).contains(&next_section_gap), "at {width}px");
    }
}

#[test]
fn the_day_comparison_shows_both_ranges_and_their_record_years() {
    for (width, units) in [(1280.0, Units::Imperial), (440.0, Units::Metric)] {
        let mut ui = UiTest::tall_demo(width);
        ui.click("Seattle");
        ui.choose_year(2016);
        ui.click(units.degree_unit());

        let panel = ui
            .background_at(ui.find("This day vs average").unwrap())
            .rect;
        let high_heading = ui.find("HIGH").unwrap();
        let low_heading = ui.find("LOW").unwrap();
        assert!(ui.find("HIGHS ACROSS THE ARCHIVE").is_none());
        assert!(ui.find("LOWS ACROSS THE ARCHIVE").is_none());
        let records = ui.archive_day().history.records;
        let endpoint = |celsius, year| {
            let label = format!("{} ({year})", units.format_temperature(celsius));
            ui.find(&label)
                .unwrap_or_else(|| panic!("missing {label:?}"))
        };
        let lowest_high = endpoint(
            records.lowest_high.weather.high_c,
            records.lowest_high.year(),
        );
        let highest_high = endpoint(
            records.highest_high.weather.high_c,
            records.highest_high.year(),
        );
        let lowest_low = endpoint(records.lowest_low.weather.low_c, records.lowest_low.year());
        let highest_low = endpoint(
            records.highest_low.weather.low_c,
            records.highest_low.year(),
        );

        for (heading, left, right) in [
            (high_heading, lowest_high, highest_high),
            (low_heading, lowest_low, highest_low),
        ] {
            assert!(panel.contains(left) && panel.contains(right));
            assert!(left.x < right.x);
            assert!(heading.y < left.y && heading.y < right.y);
        }
        assert!(highest_high.y < low_heading.y);
        assert!(highest_low.y < ui.find("Temperature history").unwrap().y);
        assert!(ui.find("The record book").is_none());
    }
}

#[test]
fn the_archive_ranges_share_a_palette_but_position_the_green_band_at_their_own_notches() {
    let mut ui = UiTest::tall_demo(440.0);
    ui.click("Seattle");
    let panel = ui.background_at(ui.find("Today vs average").unwrap()).rect;
    for key in ["±1 SD", "Avg.", "Selected"] {
        assert!(!ui.text_positions(key).any(|at| panel.contains(at)));
    }

    let mut tracks: Vec<_> = ui
        .output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh)
                if (mesh.calc_bounds().height() - 5.0).abs() < 0.01
                    && panel.contains_rect(mesh.calc_bounds()) =>
            {
                Some(mesh)
            }
            _ => None,
        })
        .collect();
    tracks.sort_by(|a, b| a.calc_bounds().top().total_cmp(&b.calc_bounds().top()));
    let [highs, lows] = tracks.as_slice() else {
        panic!("expected one gradient per range")
    };

    let colors = |track: &Mesh| {
        track
            .vertices
            .iter()
            .step_by(2)
            .map(|vertex| vertex.color)
            .collect::<Vec<_>>()
    };
    assert_eq!(colors(highs), colors(lows));
    assert_eq!(colors(highs).len(), 7);

    let history = ui.archive_day().history;
    let baseline = history.baseline.unwrap();
    let records = &history.records;
    for (track, stats, min, max) in [
        (
            highs,
            baseline.high,
            records.lowest_high.weather.high_c,
            records.highest_high.weather.high_c,
        ),
        (
            lows,
            baseline.low,
            records.lowest_low.weather.low_c,
            records.highest_low.weather.low_c,
        ),
    ] {
        let bounds = track.calc_bounds();
        let average_label = format!(
            "Avg. {}",
            Units::Imperial.format_temperature(stats.average_c)
        );
        let label = ui.find(&average_label).unwrap();
        let average_x = lerp(
            bounds.left()..=bounds.right(),
            ((stats.average_c - min) / (max - min)) as f32,
        );
        assert_eq!(ui.text_positions(&average_label).count(), 1);
        assert!(label.y > bounds.bottom());
        assert!((label.x - average_x).abs() < 2.0);

        // The third and fourth stops bound the solid green band (two vertices per stop).
        let [green_start, green_end] = [track.vertices[4], track.vertices[6]];
        assert_eq!(green_start.color, green_end.color);
        for (value, green_edge, sign) in [
            (
                stats.average_c - stats.std_dev_c,
                green_start.pos.x,
                "−1 SD",
            ),
            (stats.average_c + stats.std_dev_c, green_end.pos.x, "+1 SD"),
        ] {
            let fraction = ((value - min) / (max - min)) as f32;
            let x = lerp(bounds.left()..=bounds.right(), fraction);
            assert!((x - green_edge).abs() < 0.01);
            let deviation_label = format!("{sign}: {}", Units::Imperial.format_temperature(value));
            let label = ui.find(&deviation_label).unwrap();
            assert!(label.y < bounds.top());
            assert!((label.x - x).abs() < 2.0);

            // Both halves of the notch are at the expected temperature, leaving a gap over the line.
            for side in [-1.0, 1.0] {
                assert!(
                    ui.output.shapes.iter().any(|clipped| match &clipped.shape {
                        Shape::LineSegment { points, .. } => points.iter().all(|point| {
                            (point.x - x).abs() < 0.01
                                && (2.5..=8.0).contains(&(side * (point.y - bounds.center().y)))
                        }),
                        _ => false,
                    }),
                    "missing half of the deviation notch for {value:.2}°C"
                );
            }
        }
    }
}

#[test]
fn precipitation_is_shown_in_the_year_table_but_not_in_the_day_card() {
    let mut ui = UiTest::tall_demo(1280.0);
    ui.click("Seattle");
    let day = ui.background_at(ui.find("Today vs average").unwrap()).rect;
    let table = ui
        .background_at(ui.find("Compare years for Aug 16").unwrap())
        .rect;
    let value = Units::Imperial
        .format_precipitation(ui.archive_day().instance().unwrap().weather.precip_mm);
    for label in ["PRECIPITATION", "PRECIP.", &value] {
        assert!(!ui.text_positions(label).any(|at| day.contains(at)));
    }
    for label in ["PRECIP.", &value] {
        assert!(ui.text_positions(label).any(|at| table.contains(at)));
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
        let mut ui = UiTest::tall_demo(width);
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
fn the_year_comparison_centers_on_the_selected_year_and_scrolls_to_both_ends() {
    let mut ui = UiTest::demo(1280.0, 1200.0);
    ui.click("Seattle");
    ui.choose_year(2016);
    let target = ui.archive_day().history.in_year(1980).unwrap().date;
    let newest = ui.archive_day().history.in_year(2026).unwrap().date;

    let table = |ui: &UiTest| {
        ui.background_at(ui.find("Compare years for Aug 16").unwrap())
            .rect
    };
    let row = |ui: &UiTest, year: &str| {
        let comparison = table(ui);
        ui.text_positions(year).find(|&at| comparison.contains(at))
    };
    let selected = row(&ui, "2016").unwrap_or_else(|| {
        panic!(
            "selected date {:?}; table {:?}; visible years {:?}",
            ui.selected().date(),
            table(&ui),
            (1980..=2026)
                .filter_map(|year| row(&ui, &year.to_string()).map(|at| (year, at)))
                .collect::<Vec<_>>()
        )
    });
    assert!(row(&ui, "2017").unwrap().y < selected.y);
    assert!(row(&ui, "2015").unwrap().y > selected.y);
    assert_eq!(ui.background_at(selected).fill, Palette::LIGHT.mint);
    assert!(row(&ui, "1980").is_none());
    assert!(row(&ui, "2026").is_none());
    assert!(ui.find("Other years").is_none());

    let scroll_inside = |ui: &mut UiTest, delta| {
        let table = table(ui);
        ui.scroll_at(pos2(table.right() - 34.0, table.top() + 100.0), delta);
    };
    scroll_inside(&mut ui, 3000.0);
    assert!(row(&ui, "2026").is_some());
    scroll_inside(&mut ui, -3000.0);
    let oldest = row(&ui, "1980").expect("oldest archived year is reachable by scrolling");
    ui.click_at(oldest);
    assert_eq!(ui.selected().date(), target);
    assert!(ui.find("Temperature history").is_some());

    scroll_inside(&mut ui, 3000.0);
    ui.click_at(row(&ui, "2026").unwrap());
    assert_eq!(ui.selected().date(), newest);
}

#[test]
fn the_day_comparison_shows_independent_high_and_low_departures() {
    let mut ui = UiTest::demo(1280.0, 810.0);
    ui.click("Seattle");
    assert!(ui.find("Today vs average").is_some());
    ui.choose_year(2016);
    assert!(ui.find("This day vs average").is_some());

    for (button, units) in [("°F", Units::Imperial), ("°C", Units::Metric)] {
        ui.click(button);
        let day = ui.archive_day();
        let weather = day.instance().unwrap().weather;
        let average = day.history.baseline.unwrap();
        let blurb = |celsius_difference: f64| {
            let degrees = units.round_temperature_difference(celsius_difference);
            if degrees == 0 {
                "Near average".to_owned()
            } else {
                let direction = if degrees > 0 { "warmer" } else { "cooler" };
                format!("{}{} {direction}", degrees.abs(), units.degree_unit())
            }
        };
        for (name, temperature, baseline) in [
            ("HIGH", weather.high_c, average.high.average_c),
            ("LOW", weather.low_c, average.low.average_c),
        ] {
            let heading = ui.find(name).unwrap();
            let badge = ui
                .text_positions(&blurb(temperature - baseline))
                .find(|at| (at.y - heading.y).abs() < 20.0)
                .expect("a departure badge on the same row");
            assert!(badge.x > heading.x);
        }
    }
}

#[test]
fn the_history_overlays_can_be_toggled_independently() {
    let mut ui = UiTest::demo(1280.0, 1200.0);
    ui.click("Seattle");
    assert!(ui.find("Baseline average").is_none());
    assert!(ui.find("5-year average").is_none());

    ui.click("Baseline averages");
    assert!(ui.find("Baseline average").is_some());
    assert!(ui.find("5-year average").is_none());

    ui.click("5-year rolling averages");
    assert!(ui.find("Baseline average").is_some());
    assert!(ui.find("5-year average").is_some());

    ui.click("Baseline averages");
    assert!(ui.find("Baseline average").is_none());
    assert!(ui.find("5-year average").is_some());

    ui.click("5-year rolling averages");
    assert!(ui.find("5-year average").is_none());
}

#[test]
fn temperature_history_plots_the_selected_day_in_both_units_and_opens_a_year() {
    let mut ui = UiTest::demo(1280.0, 810.0);
    ui.click("Seattle");
    let day = ui.archive_day();
    let instances = day.history.instances();
    let count = instances.len();
    let first = *instances.last().unwrap();
    let current = day.instance().unwrap();

    ui.scroll_to_history();
    assert!(ui
        .find(&format!("August 16 · {count} archive instances"))
        .is_some());
    assert!(ui.find("YEAR BY YEAR").is_none());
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
    assert!(ui.find("Today").is_some());
    ui.click("Today");
    assert_eq!(ui.selected().date(), current.date);
}
