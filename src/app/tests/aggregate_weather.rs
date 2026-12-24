//! Month and Season navigation and their shared archive comparisons.

use super::harness::UiTest;
use crate::{archive::Resolution, catalog, theme::Palette};
use chrono::{NaiveDate, TimeDelta, TimeZone, Utc};
use eframe::egui::{Modifiers, vec2};
use std::fmt::Write;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn seattle_with_winters(width: f32, december_day: u32) -> UiTest {
    let mut ui = UiTest::new(width, 1400.0);
    ui.now = Utc
        .with_ymd_and_hms(2026, 12, december_day, 19, 0, 0)
        .unwrap();
    let place = catalog::search("Seattle")[0];
    let today = place.local_day(ui.now);
    let mut daily = String::from("STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES\n");
    // Three qualifying winters, one sparse winter, and December of this winter only.
    for (year, days, temperatures) in [
        (1975, 90, (10, 0)),
        (1991, 90, (18, 8)),
        (2024, 91, (24, 14)),
        (2025, 20, (60, 50)),
        (2027, 22, (32, 22)),
    ] {
        let span = Resolution::Season.span(date(year, 1, 1));
        for day in span.days().take(days) {
            let (high, low) = temperatures;
            writeln!(daily, "{},{day},{high},,{low},", place.station.ghcn_id).unwrap();
        }
    }
    // The latest qualifying season is Fall 2026, not the in-progress winter.
    for day in Resolution::Season.span(date(2026, 9, 1)).days() {
        writeln!(daily, "{},{day},19,,9,", place.station.ghcn_id).unwrap();
    }
    for day in Resolution::Season.span(date(1975, 3, 1)).days() {
        writeln!(daily, "{},{day},12,,2,", place.station.ghcn_id).unwrap();
    }
    ui.app
        .weather
        .load_archive_fixture(&place.station, &daily, date(2026, 12, 22));
    ui.app
        .weather
        .load_observation_fixture(&place.station, ui.now - TimeDelta::hours(1), 70.0);
    ui.app.weather.load_recent_fixture(place,
        r#"{"meta":{"sids":["USW00024233 6"]},"data":[]}"#,
        r#"{"properties":{"updateTime":"2026-12-23T14:00:00Z","maxTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-12-23T16:00:00Z/PT12H","value":55}]},"minTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-12-24T03:00:00Z/PT12H","value":40}]}}}"#,
        today);
    ui.click("Seattle");
    ui.click("°C");
    ui
}

#[test]
fn months_compare_the_same_calendar_month_using_observations_only() {
    let mut ui = seattle_with_winters(440.0, 23);
    assert!(ui.find("55°C*").is_some());
    ui.click("Month");
    assert_eq!(ui.selected().resolution(), Resolution::Month);
    for label in [
        "December 2026",
        "Dec 1–31",
        "December 2026 vs the average December",
        "Month to date · 22/31 days observed",
        "Monthly temperature history",
        "Monthly readings",
        "December · 3 finished months",
    ] {
        assert!(ui.find(label).is_some(), "missing {label}");
    }
    assert!(ui.find("55°C*").is_none());
    assert!(ui.find("Latest observation").is_none());

    ui.choose_year(2024); // December 2024 is too sparse; the picker falls back to February.
    assert!(ui.find("February 2024").is_some());
    ui.click("Feb");
    assert!(ui.find("Dec").is_none());
    ui.click("Jan");
    assert_eq!(ui.selected().date(), date(2024, 1, 1));
    ui.click("Jan");
    ui.click("Feb");
    assert!(ui.find("February 2024").is_some());
    assert!(ui.find("Feb 1–29").is_some());
    assert!(ui.find("29/29 days observed").is_some());
    let comparison = ui.find("February 2024 vs the average February").unwrap();
    let card = ui.background_at(comparison).rect;
    for value in ["24°C", "19°C", "14°C"] {
        assert!(ui.text_positions(value).any(|point| card.contains(point)));
    }
    ui.click("This month");
    assert_eq!(ui.selected().date(), ui.selected().today());
    assert!(ui.find("December 2026").is_some());
}

#[test]
fn december_appears_as_soon_as_the_twenty_second_observed_day_is_complete() {
    let mut ui = seattle_with_winters(1280.0, 22);
    ui.click("Month");
    assert!(ui.find("December 2026").is_none());
    assert!(ui.find("November 2026").is_some());
    assert!(ui.find("This month").is_none());

    ui.now += chrono::TimeDelta::days(1);
    ui.frame(vec![], Modifiers::NONE);
    assert!(ui.find("December 2026").is_some());
    assert!(ui.find("Month to date · 22/31 days observed").is_some());
}

#[test]
fn winter_uses_its_ending_year_for_navigation_records_and_baselines() {
    let mut ui = seattle_with_winters(1280.0, 23);
    ui.click("Season");
    assert_eq!(ui.selected().resolution(), Resolution::Season);
    assert_eq!(ui.app.displayed_selection().unwrap().period().year(), 2026);
    for label in [
        "Fall 2026",
        "Sep 1–Nov 30",
        "Fall 2026 vs the average Fall",
        "91/91 days observed",
        "Seasonal temperature history",
        "Seasonal readings",
        "Fall · 1 finished season",
    ] {
        assert!(ui.find(label).is_some(), "missing {label}");
    }
    assert!(ui.find("55°C*").is_none());
    assert!(ui.find("Latest observation").is_none());
    assert!(ui.find("60°C").is_none());
    assert!(ui.find("Winter 2027").is_none());
    assert!(ui.find("This season").is_none());
    ui.click("Month");
    assert!(ui.find("December 2026").is_some());
    ui.click("Season");
    assert!(ui.find("Fall 2026").is_some());

    ui.choose_year(2024);
    assert_eq!(ui.selected().date(), date(2023, 12, 1));
    assert!(ui.find("Winter 2024").is_some());
    assert!(ui.find("Dec 1, 2023–Feb 29, 2024").is_some());
    let comparison = ui.find("Winter 2024 vs the average Winter").unwrap();
    let card = ui.background_at(comparison).rect;
    assert!(card.contains(ui.find("Avg. 18°C").unwrap())); // Winter 1991 includes Dec 1990 and belongs to the modern baseline.
    assert!(card.contains(ui.find("24°C (2024)").unwrap()));
    ui.click("Highs");
    ui.click("Lows");
    assert!(
        ui.find("Selected year: 2024  ·  Avg. high 24°C  ·  Avg. midpoint 19°C  ·  Avg. low 14°C")
            .is_some()
    );
    ui.click("1961–1990");
    assert!(ui.find("Avg. 10°C").is_some());
    assert!(ui.find("1991–2020 average").is_some());
    let oldest = ui
        .circles(2.0)
        .into_iter()
        .filter(|marker| marker.fill == Palette::LIGHT.hot)
        .min_by(|a, b| a.center.x.total_cmp(&b.center.x))
        .unwrap();
    ui.click_at(oldest.center + vec2(1.0, 0.0));
    assert_eq!(ui.selected().date(), date(1974, 12, 1));
    assert!(ui.find("Winter 1975").is_some());

    ui.click("Winter");
    ui.click("Spring");
    assert_eq!(ui.selected().date(), date(1975, 3, 1));
    assert!(ui.find("Spring 1975").is_some());
    assert!(ui.find("Mar 1–May 31").is_some());
    assert!(ui.find("This season").is_none());
}
