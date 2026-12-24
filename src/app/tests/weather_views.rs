//! What the dashboard shows for a day, its records and its history.

use super::{fixtures::aug_16_card_title, harness::UiTest};
use crate::{
    archive::{BaselinePeriod, TemperatureKind, Units},
    theme::Palette,
};
use eframe::egui::{Mesh, Shape, lerp, pos2, vec2};

#[test]
fn the_location_map_shows_coordinates_in_the_footer_instead_of_a_title() {
    let mut ui = UiTest::tall_with_history(1280.0);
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
        let mut ui = UiTest::tall_with_history(width);
        ui.click("Seattle");
        ui.choose_year(2016);
        let reading = ui
            .background_at(ui.find(&aug_16_card_title(2016)).unwrap())
            .rect;
        let map = ui
            .background_at(ui.find("47.61° N  ·  122.33° W").unwrap())
            .rect;
        assert!(ui.find("LOCATION ATLAS").is_none());
        let credit = ui
            .find("NOAA/NCEI GHCN-Daily")
            .expect("daily source citation");
        let history = ui
            .background_at(ui.find("Temperature history").unwrap())
            .rect;

        assert!(reading.right() < map.left(), "at {width}px");
        assert!((reading.top() - map.top()).abs() <= 1.0, "at {width}px");
        assert!(reading.height() < 340.0, "at {width}px: {reading:?}");
        assert!(credit.y > reading.bottom());
        // The station name can wrap onto a second line at intermediate widths.
        let credit_bottom = ui
            .output
            .shapes
            .iter()
            .filter_map(|clipped| {
                let Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                let bounds = text.visual_bounding_rect();
                (bounds.top() >= reading.bottom() && bounds.bottom() <= history.top())
                    .then_some(bounds.bottom())
            })
            .reduce(f32::max)
            .expect("source text between the day card and history");
        let next_section_gap = history.top() - credit_bottom;
        assert!(
            (0.0..=30.0).contains(&next_section_gap),
            "{width}px: {next_section_gap} points after the source"
        );
    }
}

#[test]
fn a_long_comparison_title_keeps_the_baseline_note_inside_the_card() {
    for width in [1280.0, 440.0] {
        let mut ui = UiTest::tall_with_history(width);
        ui.click("Seattle");
        let title = ui.find(&aug_16_card_title(2026)).unwrap();
        let baseline = ui.find("1991–2020 baseline").unwrap();
        assert!(ui.background_at(title).rect.contains(baseline));
        if width == 440.0 {
            assert!(baseline.y > title.y);
        } else {
            assert!(
                baseline.x > title.x && (baseline.y - title.y).abs() < 8.0,
                "title {title:?}, baseline {baseline:?}"
            );
        }
    }
}

#[test]
fn the_day_comparison_shows_all_three_ranges_and_their_record_years() {
    for (width, units) in [(1280.0, Units::Imperial), (440.0, Units::Metric)] {
        let mut ui = UiTest::tall_with_history(width);
        ui.click("Seattle");
        ui.choose_year(2016);
        ui.click(units.degree_unit());

        let panel = ui
            .background_at(ui.find(&aug_16_card_title(2016)).unwrap())
            .rect;
        assert!(ui.find("HIGHS ACROSS THE ARCHIVE").is_none());
        assert!(ui.find("LOWS ACROSS THE ARCHIVE").is_none());
        let records = ui.history().records;
        let endpoint = |celsius, year| {
            let label = format!("{} ({year})", units.format_temperature(celsius));
            ui.find(&label)
                .unwrap_or_else(|| panic!("missing {label:?}"))
        };
        let mut previous_bottom = panel.top();
        for kind in TemperatureKind::ALL {
            let heading = ui.find(&kind.label().to_uppercase()).unwrap();
            let (low, high) = records.range(kind);
            let left = endpoint(low.weather.temperature(kind), low.year);
            let right = endpoint(high.weather.temperature(kind), high.year);
            assert!(panel.contains(left) && panel.contains(right));
            assert!(left.x < right.x);
            assert!(heading.y < left.y && heading.y < right.y);
            assert!(heading.y > previous_bottom);
            previous_bottom = left.y.max(right.y);
        }
        assert!(previous_bottom < ui.find("Temperature history").unwrap().y);
        assert!(ui.find("The record book").is_none());
    }
}

#[test]
fn the_archive_ranges_share_a_palette_but_position_the_green_band_at_their_own_notches() {
    let mut ui = UiTest::tall_with_history(440.0);
    ui.click("Seattle");
    let panel = ui
        .background_at(ui.find(&aug_16_card_title(2026)).unwrap())
        .rect;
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
    assert_eq!(tracks.len(), TemperatureKind::ALL.len());

    let colors = |track: &Mesh| {
        track
            .vertices
            .iter()
            .step_by(2)
            .map(|vertex| vertex.color)
            .collect::<Vec<_>>()
    };
    for track in &tracks {
        assert_eq!(colors(track), colors(tracks[0]));
        assert_eq!(colors(track).len(), 7);
    }

    let history = ui.history();
    let baseline = history.baseline_for(BaselinePeriod::Modern).unwrap();
    let records = &history.records;
    for (kind, track) in TemperatureKind::ALL.into_iter().zip(tracks) {
        let stats = baseline.temperature(kind);
        let (low, high) = records.range(kind);
        let min = low.weather.temperature(kind);
        let max = high.weather.temperature(kind);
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
fn the_history_plot_uses_the_full_width_without_a_compare_years_table() {
    for width in [1280.0, 1000.0, 800.0, 440.0] {
        let mut ui = UiTest::tall_with_history(width);
        ui.click("Seattle");
        ui.click("Highs");
        let title = ui.find("Temperature history").unwrap();
        assert!(ui.find("Compare years for Aug 16").is_none());
        let history_card = ui.background_at(title).rect;
        let marker = ui
            .circles(2.0)
            .into_iter()
            .find(|circle| circle.fill == Palette::LIGHT.hot)
            .unwrap();
        let plot = ui.background_at(marker.center).rect;

        assert!(history_card.contains_rect(plot), "at {width}px");
        assert!(plot.width() >= history_card.width() - 100.0, "at {width}px");
    }
}

#[test]
fn the_page_can_scroll_to_the_end_of_the_history_plot() {
    const FOOTER: &str = "Hover for temperatures. Click a year to open its instance.";
    for width in [1280.0, 440.0] {
        let height = 560.0;
        let mut ui = UiTest::with_history(width, height);
        ui.click("Seattle");
        assert!(ui.find(FOOTER).is_none(), "at {width}px");
        ui.scroll_at(pos2(width / 2.0, height - 30.0), -2000.0);
        let footer = ui
            .find(FOOTER)
            .unwrap_or_else(|| panic!("chart footer at {width}px"));
        let card = ui.background_at(footer).rect;
        assert!(card.bottom() <= height, "at {width}px: {card:?}");
    }
}

#[test]
fn the_day_comparison_shows_independent_temperature_departures() {
    let mut ui = UiTest::with_history(1280.0, 810.0);
    ui.click("Seattle");
    assert!(ui.find(&aug_16_card_title(2026)).is_some());
    ui.choose_year(2016);
    assert!(ui.find("August 16th, 2016").is_some());

    for (button, units) in [("°F", Units::Imperial), ("°C", Units::Metric)] {
        ui.click(button);
        let weather = ui.archive()[&ui.selected().date()];
        let average = ui.history().baseline_for(BaselinePeriod::Modern).unwrap();
        let blurb = |celsius_difference: f64| {
            let degrees = units.round_temperature_difference(celsius_difference);
            if degrees == 0 {
                "Near average".to_owned()
            } else {
                let direction = if degrees > 0 { "warmer" } else { "cooler" };
                format!("{}{} {direction}", degrees.abs(), units.degree_unit())
            }
        };
        for kind in TemperatureKind::ALL {
            let heading = ui.find(&kind.label().to_uppercase()).unwrap();
            let difference = weather.temperature(kind) - average.temperature(kind).average_c;
            let badge = ui
                .text_positions(&blurb(difference))
                .find(|at| (at.y - heading.y).abs() < 20.0)
                .expect("a departure badge on the same row");
            assert!(badge.x > heading.x);
        }
    }
}

#[test]
fn the_modern_and_wmo_overlays_can_be_toggled_independently() {
    let mut ui = UiTest::with_history(1280.0, 1200.0);
    ui.click("Seattle");
    assert!(ui.find("1991–2020 average").is_some());
    assert!(ui.find("1961–1990 average").is_none());

    ui.click("1961–1990 averages");
    assert!(ui.find("1991–2020 average").is_some());
    assert!(ui.find("1961–1990 average").is_some());

    ui.click("1991–2020 averages");
    assert!(ui.find("1991–2020 average").is_none());
    assert!(ui.find("1961–1990 average").is_some());
    assert!(ui.find("1991–2020 baseline").is_some()); // The comparison card did not change reference.

    ui.click("1961–1990 averages");
    assert!(ui.find("1961–1990 average").is_none());
}

#[test]
fn chart_controls_can_isolate_temperatures_show_only_averages_or_hide_everything() {
    let mut ui = UiTest::tall_with_history(1280.0);
    ui.click("Seattle");
    let baseline_colors = |ui: &UiTest| {
        ui.output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::LineSegment { points, stroke }
                    if stroke.width == 1.0
                        && points[0].y == points[1].y
                        && [
                            Palette::LIGHT.hot,
                            Palette::LIGHT.cold,
                            Palette::LIGHT.midpoint,
                        ]
                        .contains(&stroke.color) =>
                {
                    Some(stroke.color)
                }
                _ => None,
            })
            .collect::<std::collections::HashSet<_>>()
    };

    assert_eq!(baseline_colors(&ui), [Palette::LIGHT.midpoint].into());
    assert!(ui.find("1991–2020 average").is_some());
    assert!(ui.find("Daily midpoint").is_some());
    assert!(ui.find("Daily high").is_none());
    assert!(ui.find("Daily low").is_none());
    let readings_hint = "Hover for temperatures. Click a year to open its instance.";
    assert!(ui.find(readings_hint).is_some());

    ui.click("Highs");
    ui.click("Midpoints");
    assert_eq!(baseline_colors(&ui), [Palette::LIGHT.hot].into());
    assert!(ui.find("Daily low").is_none());
    assert!(
        ui.circles(2.0)
            .iter()
            .any(|marker| marker.fill == Palette::LIGHT.hot)
    );

    ui.click("Lows");
    ui.click("Highs");
    assert_eq!(baseline_colors(&ui), [Palette::LIGHT.cold].into());
    assert!(ui.find("Daily high").is_none());
    assert!(
        !ui.circles(2.0)
            .iter()
            .any(|marker| marker.fill == Palette::LIGHT.hot)
    );

    ui.click("Midpoints");
    ui.click("Daily readings");
    assert_eq!(
        baseline_colors(&ui),
        [Palette::LIGHT.cold, Palette::LIGHT.midpoint].into()
    );
    assert!(ui.find(readings_hint).is_none());
    assert!(
        !ui.output.shapes.iter().any(|clipped| match &clipped.shape {
            Shape::Rect(shape) => shape.fill == Palette::LIGHT.cold,
            Shape::Path(shape) => shape.fill == Palette::LIGHT.midpoint,
            _ => false,
        })
    );

    ui.click("Lows");
    ui.click("Midpoints");
    assert!(ui.find("No temperatures selected.").is_some());
    assert!(baseline_colors(&ui).is_empty());
    assert!(
        ui.find("MIDPOINT").is_some(),
        "chart settings must not change the day card"
    );
}

#[test]
fn temperature_history_plots_the_selected_day_in_both_units_and_opens_a_year() {
    let mut ui = UiTest::with_history(1280.0, 810.0);
    ui.click("Seattle");
    let instances = ui.observed_instances();
    let count = instances.len();
    let first = *instances.last().unwrap();
    let today = ui.selected().today();

    ui.scroll_to_history();
    ui.click("Highs");
    ui.click("Lows");
    assert!(
        ui.find(&format!("August 16 · {count} archive instances"))
            .is_some()
    );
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
        "Preview year: {}  ·  High {}  ·  Midpoint {}  ·  Low {}",
        first.year,
        Units::Imperial.format_temperature(first.weather.high_c),
        Units::Imperial.format_temperature(first.weather.temperature(TemperatureKind::Midpoint)),
        Units::Imperial.format_temperature(first.weather.low_c),
    );
    assert!(ui.find(&preview).is_some());
    assert_eq!(ui.selected().date(), today);

    ui.click_at(first_marker);
    assert_eq!(ui.selected().period().year(), first.year);

    ui.click("°C");
    let selected_reading = format!(
        "Selected year: {}  ·  High {}  ·  Midpoint {}  ·  Low {}",
        first.year,
        Units::Metric.format_temperature(first.weather.high_c),
        Units::Metric.format_temperature(first.weather.temperature(TemperatureKind::Midpoint)),
        Units::Metric.format_temperature(first.weather.low_c),
    );
    assert!(ui.text_positions("°C").count() >= 2);
    assert!(ui.find(&selected_reading).is_some());

    ui.click("Back to top ↑");
    assert!(ui.find("Today").is_some());
    ui.click("Today");
    assert_eq!(ui.selected().date(), today);
}
