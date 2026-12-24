//! End-to-end coverage for the observed weekly dashboard and its shared chart.

use super::harness::UiTest;
use crate::{
    archive::{CalendarWeek, Resolution},
    catalog,
    theme::Palette,
};
use chrono::{NaiveDate, TimeDelta, TimeZone, Utc};
use eframe::egui::{Modifiers, Shape, vec2};
use std::fmt::Write;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn seattle_weeks(width: f32, height: f32) -> UiTest {
    let mut ui = UiTest::new(width, height);
    ui.now = Utc.with_ymd_and_hms(2026, 3, 28, 19, 0, 0).unwrap();
    let place = catalog::search("Seattle")[0];
    let today = place.local_day(ui.now);
    let week = CalendarWeek::from(today);
    let mut daily = String::from("STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES\n");
    for (year, count, high, low) in [
        (1975, 7, 10, 0),
        (2009, 5, 18, 8),
        (2024, 7, 24, 14),
        (2025, 4, 50, 40),
        (2026, 2, 30, 20),
    ] {
        for day in week.in_year(year).unwrap().days().take(count) {
            writeln!(daily, "{},{day},{high},,{low},", place.station.ghcn_id).unwrap();
        }
    }
    ui.app
        .weather
        .load_archive_fixture(&place.station, &daily, today.pred_opt().unwrap());
    ui.app
        .weather
        .load_observation_fixture(&place.station, ui.now - TimeDelta::hours(1), 70.0);
    ui.app.weather.load_recent_fixture(place,
        r#"{"meta":{"sids":["USW00024233 6"]},"data":[]}"#,
        r#"{"properties":{"updateTime":"2026-03-28T14:00:00Z","maxTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-03-28T15:00:00Z/PT12H","value":55}]},"minTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-03-29T02:00:00Z/PT12H","value":40}]}}}"#,
        today);
    ui.click("Seattle");
    ui
}

#[test]
fn the_week_view_uses_finished_years_and_opens_the_same_week_from_its_chart() {
    let mut ui = seattle_weeks(1280.0, 1400.0);
    ui.click("°C");
    let day = ui.selected().date();
    assert!(ui.find("Latest observation").is_some());
    assert!(ui.find("55°C*").is_some());

    ui.click("Week");
    assert_eq!(ui.selected().resolution(), Resolution::Week);
    assert_eq!(ui.selected().date(), day);
    for label in [
        "Mar 26–Apr 1, 2026",
        "Week 13",
        "Mar 26–Apr 1 2026 vs the average Mar 26–Apr 1",
        "AVG. HIGH",
        "AVG. MIDPOINT",
        "AVG. LOW",
        "Week to date · 2/7 days observed",
        "Week 13 · 3 finished weeks",
        "Weekly temperature history",
        "Weekly readings",
        "30°C",
        "25°C",
        "20°C",
    ] {
        assert!(ui.find(label).is_some(), "missing {label}");
    }
    let heading = ui.find("Mar 26–Apr 1, 2026").unwrap();
    let subtitle = ui.find("Week 13").unwrap();
    assert!(heading.y < subtitle.y);
    assert!(ui.find("55°C*").is_none());
    assert!(ui.find("Latest observation").is_none());
    assert!(ui.find("Daily temperatures source").is_none());
    ui.click("Highs");
    ui.click("Lows");
    let markers: Vec<_> = ui
        .circles(2.0)
        .into_iter()
        .filter(|marker| marker.fill == Palette::LIGHT.hot)
        .collect();
    assert_eq!(markers.len(), 3); // Neither this week nor the sparse 2025 week is plotted.

    ui.choose_year(2009);
    assert_eq!(ui.selected().date(), date(2009, 3, 26));
    assert!(ui.find("Mar 26–Apr 1, 2009").is_some());
    assert!(
        ui.find("Mar 26–Apr 1 2009 vs the average Mar 26–Apr 1")
            .is_some()
    );
    assert!(
        ui.text_positions("Mar 26–Apr 1 · 5/7 days observed")
            .next()
            .is_some()
    );
    assert!(
        ui.find("Selected year: 2009  ·  Avg. high 18°C  ·  Avg. midpoint 13°C  ·  Avg. low 8°C")
            .is_some()
    );
    assert!(ui.find("Avg. 18°C").is_some());
    ui.click("1961–1990");
    assert!(ui.find("Avg. 10°C").is_some());
    assert!(ui.find("1991–2020 average").is_some());
    let first = ui
        .circles(2.0)
        .into_iter()
        .filter(|marker| marker.fill == Palette::LIGHT.hot)
        .min_by(|a, b| a.center.x.total_cmp(&b.center.x))
        .unwrap();
    ui.click_at(first.center + vec2(1.0, 0.0));
    assert_eq!(ui.selected().date(), date(1975, 3, 26));
    assert_eq!(ui.selected().resolution(), Resolution::Week);

    ui.click("This week");
    assert_eq!(ui.selected().date(), day);
    ui.click("Day");
    assert_eq!(ui.selected().date(), day);
    assert!(ui.find("Mar 28th 2026 vs the average Mar 28th").is_some());
}

#[test]
fn a_week_comparison_range_fits_in_a_narrow_window() {
    let mut ui = seattle_weeks(440.0, 560.0);
    ui.click("Week");

    let title = ui
        .output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text)
                if text.galley.text() == "Mar 26–Apr 1 2026 vs the average Mar 26–Apr 1" =>
            {
                Some(text)
            }
            _ => None,
        })
        .expect("week comparison title");
    assert_eq!(title.galley.rows.len(), 1);
    let bounds = title.visual_bounding_rect();
    let card = ui.background_at(bounds.center()).rect;
    assert!(card.contains_rect(bounds));
    assert!(card.contains(ui.find("1991–2020 baseline").unwrap()));
}

#[test]
fn week_selection_supports_the_full_archive_and_never_offers_future_weeks() {
    for (width, height) in [(1280.0, 850.0), (440.0, 560.0)] {
        let mut ui = seattle_weeks(width, height);
        ui.click("Week");
        ui.click("13");
        assert!(ui.find("14").is_none(), "future week at {width}px");
        ui.click("1");
        assert_eq!(ui.selected().date(), date(2026, 1, 1));
        assert!(ui.find("Jan 1–7, 2026").is_some());
        ui.click("This week");
        assert!(ui.find("Mar 26–Apr 1, 2026").is_some());
        ui.choose_year(2025);
        assert!(ui.find("Mar 26–Apr 1, 2025").is_some());
        ui.scroll_at(eframe::egui::pos2(width - 17.0, height / 2.0), -240.0);
        assert!(
            ui.find("Not enough observations to average this week (at least 5 days needed).")
                .is_some()
        );
    }
}

#[test]
fn a_short_window_can_scroll_the_week_picker_to_week_52() {
    let mut ui = seattle_weeks(440.0, 360.0);
    ui.click("Week");
    ui.choose_year(2009);
    ui.click("13");
    let menu = ui
        .text_positions("16")
        .last()
        .expect("a week number inside the open menu");
    ui.scroll_at(menu, -400.0);
    let week_52 = ui
        .text_positions("52")
        .last()
        .expect("Week 52 after scrolling the menu");
    ui.click_at(week_52);
    assert!(ui.find("Dec 24–31, 2009").is_some());
    assert!(ui.find("Week 52").is_some());
}

#[test]
fn the_current_week_joins_history_when_it_ends_and_not_before() {
    let mut ui = seattle_weeks(1280.0, 1400.0);
    ui.click("Week");
    let place = ui.selected().place();
    let span = ui.selected().period();
    let mut daily = String::from("STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES\n");
    for day in span.days().take(5) {
        writeln!(daily, "{},{day},30,,20,", place.station.ghcn_id).unwrap();
    }
    ui.app
        .weather
        .load_archive_fixture(&place.station, &daily, span.end);
    ui.now = Utc.with_ymd_and_hms(2026, 4, 1, 19, 0, 0).unwrap();
    ui.frame(vec![], Modifiers::NONE);
    assert!(ui.find("Week to date · 5/7 days observed").is_some());
    assert!(
        ui.find("No finished weeks with enough observations for Week 13.")
            .is_some()
    );

    ui.now = Utc.with_ymd_and_hms(2026, 4, 2, 19, 0, 0).unwrap();
    ui.frame(vec![], Modifiers::NONE);
    // At the next local day, Week 13 can be opened and does not need a forecast.
    ui.click("14");
    ui.click("13");
    assert!(ui.find("Week 13 · 1 finished week").is_some());
}
