//! Opt-in older archive and configurable comparison windows.

use super::harness::UiTest;
use crate::{
    archive::{BaselinePeriod, DailyArchive, Weather, FIRST_DATE, OLDER_FIRST_DATE},
    catalog,
};
use chrono::NaiveDate;
use eframe::egui::{Key, Modifiers};

#[test]
fn older_records_need_an_explicit_request_and_only_extend_the_selected_city() {
    let mut ui = UiTest::tall_with_history(1280.0);
    ui.click("Seattle");
    assert_eq!(ui.selected().first_date(), FIRST_DATE);
    ui.click("1931–1960");
    assert_eq!(ui.app.comparison_period, BaselinePeriod::Early);
    assert!(ui.find("Baseline unavailable").is_some());
    assert!(ui.find("Load older records").is_some());
    ui.click("Load older records");
    assert!(ui.find("Retry older records").is_some()); // The headless app has no HTTP client.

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
    assert!(ui.find("1931–1960 archive loaded").is_some());
    assert!(ui.find("1931–1960 baseline").is_some());
    ui.click("1931–1960 averages");
    assert!(ui.find("1931–1960 average").is_some());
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
    assert!(ui.find("Load older records").is_some());
    let station = &catalog::search("Seattle")[0].station;
    assert_eq!(
        ui.app
            .weather
            .station_weather(station, ui.selected().today())
            .first_date(),
        OLDER_FIRST_DATE
    );
}
