//! Opt-in older archive and configurable comparison windows.

use super::harness::UiTest;
use crate::{
    archive::{BaselinePeriod, DailyArchive, Weather, FIRST_DATE, OLDER_FIRST_DATE},
    catalog,
    weather_data::OlderStatus,
};
use chrono::NaiveDate;
use eframe::egui::{Key, Modifiers, Pos2, Shape};

#[test]
fn comparison_choices_run_oldest_first_with_a_separate_custom_baseline() {
    let reading_order = |left: Pos2, right: Pos2| {
        right.y - left.y > 10.0 || ((right.y - left.y).abs() < 3.0 && left.x < right.x)
    };
    for (width, custom_wraps) in [(1280.0, false), (820.0, false), (440.0, true)] {
        let mut ui = UiTest::tall_with_history(width);
        ui.click("Seattle");
        let choices = [
            "Compare to:",
            "1931–1960",
            "1961–1990",
            "1991–2020",
            "1931–2020",
            "(90-year average)",
        ]
        .map(|label| ui.find(label).unwrap_or_else(|| panic!("missing {label}")));
        assert!(
            choices
                .windows(2)
                .all(|pair| reading_order(pair[0], pair[1])),
            "at {width}px: {choices:?}"
        );
        let [_, _, _, modern, custom, caption] = choices;
        assert!(custom.x < caption.x && (custom.y - caption.y).abs() < 2.0);

        // The divider must follow the custom baseline to the next row on narrow windows.
        let divider = ui
            .output
            .shapes
            .iter()
            .find_map(|shape| match shape.shape {
                Shape::LineSegment { points: [a, b], .. }
                    if a.x == b.x
                        && (0.0..70.0).contains(&(custom.x - a.x))
                        && a.y < custom.y
                        && custom.y < b.y =>
                {
                    Some(a.x)
                }
                _ => None,
            })
            .expect("vertical divider beside the custom baseline");
        if custom_wraps {
            assert!(custom.y > modern.y, "at {width}px");
        } else {
            assert!(modern.x < divider && (modern.y - custom.y).abs() < 2.0);
        }
        assert_eq!(ui.app.comparison_period, BaselinePeriod::Modern);
        ui.click("1931–2020");
        assert_eq!(ui.app.comparison_period, BaselinePeriod::Custom);
    }
}

#[test]
fn either_older_comparison_requests_the_archive_without_a_separate_button() {
    for period in [BaselinePeriod::Early, BaselinePeriod::Custom] {
        let mut ui = UiTest::tall_with_history(1280.0);
        ui.click("Seattle");
        ui.click("1961–1990");
        assert_eq!(older_status(&ui), OlderStatus::NotRequested);
        ui.click(period.label());
        assert_eq!(ui.app.comparison_period, period);
        assert_eq!(older_status(&ui), OlderStatus::Failed); // No HTTP client in a headless test.
        assert!(ui.find("Couldn’t load 1931–1960 records.").is_some());
        assert!(ui.find("Baseline unavailable").is_some());
        assert!(ui.find("Load older records").is_none());
    }
}

#[test]
fn enabling_either_older_overlay_requests_the_archive_without_changing_the_card() {
    for period in [BaselinePeriod::Early, BaselinePeriod::Custom] {
        let mut ui = UiTest::tall_with_history(1280.0);
        ui.click("Seattle");
        ui.click("1961–1990 averages");
        assert_eq!(older_status(&ui), OlderStatus::NotRequested);
        ui.click(&format!("{} averages", period.label()));
        assert_eq!(older_status(&ui), OlderStatus::Failed);
        assert_eq!(ui.app.comparison_period, BaselinePeriod::Modern);
        assert!(ui.find("1991–2020 baseline").is_some());
        assert!(ui.find("Couldn’t load 1931–1960 records.").is_some());
        assert!(ui.find(&format!("{} average", period.label())).is_none());
    }
}

#[test]
fn one_download_supplies_both_older_baselines_and_only_extends_the_selected_city() {
    let mut ui = UiTest::tall_with_history(1280.0);
    ui.click("Seattle");
    ui.click("°C");
    assert_eq!(ui.selected().first_date(), FIRST_DATE);
    ui.click("1931–2020");
    assert!(ui.find("Baseline unavailable").is_some());

    let station = &ui.selected().place().station;
    let date = NaiveDate::from_ymd_opt(1941, 8, 16).unwrap();
    ui.app.weather.load_older_fixture(
        station,
        DailyArchive::from([(
            date,
            Weather {
                high_c: 10.0,
                low_c: 0.0,
                precip_mm: None,
            },
        )]),
    );
    ui.frame(vec![], Modifiers::NONE);
    assert_eq!(ui.selected().first_date(), OLDER_FIRST_DATE);
    assert!(ui.find("1931–2020 baseline").is_some());
    assert!(ui.find("Avg. 21°C").is_some()); // Includes 1941, not the much warmer 2025.
    ui.click("1931–1960 averages");
    assert!(ui.find("1931–1960 average").is_some());
    assert!(ui.find("1931–2020 baseline").is_some());
    let point = ui
        .circles(2.0)
        .into_iter()
        .filter(|marker| marker.fill == crate::theme::Palette::LIGHT.hot)
        .min_by(|a, b| a.center.x.total_cmp(&b.center.x))
        .unwrap();
    ui.click_at(point.center + eframe::egui::vec2(1.0, 0.0));
    assert_eq!(ui.selected().date(), date);

    ui.search_for("Miami");
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place().id, "mia");
    assert_eq!(ui.selected().first_date(), FIRST_DATE);
    assert_eq!(older_status(&ui), OlderStatus::NotRequested);
    ui.click("1931–2020"); // The comparison is still selected, but Miami hasn't been checked.
    assert_eq!(older_status(&ui), OlderStatus::Failed);
    let station = &catalog::search("Seattle")[0].station;
    assert_eq!(
        ui.app
            .weather
            .station_weather(station, ui.selected().today())
            .first_date(),
        OLDER_FIRST_DATE
    );
}

fn older_status(ui: &UiTest) -> OlderStatus {
    let selection = ui.selected();
    ui.app
        .weather
        .station_weather(&selection.place().station, selection.today())
        .older_status()
}
