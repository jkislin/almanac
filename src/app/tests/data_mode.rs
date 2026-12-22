//! Switching weather sources without losing the open page or showing simulated readings as real.

use super::harness::UiTest;
use crate::{
    archive::{DataMode, Units},
    theme::Palette,
};
use eframe::egui::{Key, Modifiers};

const UNAVAILABLE: &str = "Unavailable";

#[test]
fn real_mode_starts_with_a_notice_and_leaves_locations_browsable() {
    let mut ui = UiTest::new(1280.0, 810.0);
    assert!(ui.app.data_mode == DataMode::Real);
    assert!(ui.find("Real data").is_some() && ui.find("Demo data").is_some());
    assert!(ui.find(UNAVAILABLE).is_none());

    ui.click("Seattle");
    assert!(ui.find(UNAVAILABLE).is_some());
    assert!(ui.find("August 16, 2026").is_some());
    assert!(ui.find("47.61° N  ·  122.33° W").is_some());
    assert!(ui.selected().demo_day().is_none());
    assert!(ui.find("Today vs average").is_none());
    assert!(ui
        .find("The latest station temperature is unavailable.")
        .is_some());

    ui.search_for("San Diego");
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place().id, "san");
    assert!(ui.find("August 16, 2026").is_some());
    assert!(ui.selected().demo_day().is_none());
}

#[test]
fn saranac_lake_is_only_available_in_demo_mode() {
    let mut ui = UiTest::demo(1280.0, 810.0);
    ui.search_for("Saranac Lake");
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place().id, "slk");
    assert!(ui.find("Today vs average").is_some());

    ui.click("Real data");
    assert!(ui.app.selection.is_none());
    assert!(ui.find("Saranac Lake").is_none());
    ui.search_for("Saranac Lake");
    assert!(ui.find("No city matches that search.").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert!(ui.app.selection.is_none());
}

#[test]
fn only_the_pilot_cities_appear_in_real_mode_and_other_cities_remain_in_demo() {
    let mut ui = UiTest::new(1280.0, 810.0);
    let map_pins = |ui: &UiTest| {
        ui.circles(3.1)
            .into_iter()
            .filter(|pin| pin.fill == Palette::LIGHT.green)
            .count()
    };
    assert_eq!(map_pins(&ui), 5);
    assert!(ui.find("5 CITIES").is_some());
    assert!(ui.find("San Diego").is_some());
    assert!(ui.find("Tokyo").is_none());

    ui.search_for("Tokyo");
    assert!(ui.find("No city matches that search.").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert!(ui.app.selection.is_none());
    ui.key(Key::Escape, Modifiers::NONE);

    ui.click("Demo data");
    assert!(map_pins(&ui) > 5);
    ui.key(Key::K, Modifiers::COMMAND);
    assert!(ui.find("Tokyo, Japan").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.selected().place().id, "tyo");
    ui.click("Real data");
    // A city outside the pilot returns to the available choices on Home.
    assert!(ui.app.selection.is_none());
    assert_eq!(map_pins(&ui), 5);
    assert!(ui.find(UNAVAILABLE).is_none());
}

#[test]
fn the_notice_fits_inside_the_switch_without_moving_the_page() {
    for (width, height) in [(1280.0, 810.0), (440.0, 560.0)] {
        let mut ui = UiTest::new(width, height);
        let home_title = ui.find("Is this weather\nnormal?").unwrap();
        let real_button = ui.background_at(ui.find("Real data").unwrap()).rect;
        assert!(ui.find(UNAVAILABLE).is_none());

        ui.click("Demo data");
        assert_eq!(ui.find("Is this weather\nnormal?").unwrap(), home_title);
        assert_eq!(
            ui.background_at(ui.find("Real data").unwrap()).rect,
            real_button
        );
        assert!(ui.find(UNAVAILABLE).is_none());

        ui.click("Seattle");
        let city_date = ui.find("August 16, 2026").unwrap();
        let real_button = ui.background_at(ui.find("Real data").unwrap()).rect;
        ui.click("Real data");
        assert_eq!(ui.find("August 16, 2026").unwrap(), city_date);
        assert_eq!(
            ui.background_at(ui.find("Real data").unwrap()).rect,
            real_button
        );
        assert!(real_button.contains(ui.find(UNAVAILABLE).unwrap()));
    }
}

#[test]
fn the_switch_stays_at_the_top_and_keeps_the_selected_date_and_units() {
    for (width, height) in [(1280.0, 810.0), (440.0, 560.0)] {
        let mut ui = UiTest::demo(width, height);
        assert!(ui.find(UNAVAILABLE).is_none());
        ui.click("Seattle");
        ui.click("10 years ago");
        ui.click("°C");
        let saved = ui.archive_day().instance().unwrap();
        ui.click("Temperature history ↓");
        assert!(ui.find("Temperature history").is_some());
        assert!(ui.find("Real data").unwrap().y < 98.0);

        ui.click("Real data");
        assert!(ui.find(UNAVAILABLE).is_some());
        assert!(ui.selected().demo_day().is_none());
        assert_eq!(ui.selected().place().id, "sea");
        assert_eq!(ui.selected().date(), saved.date);
        assert!(ui.find("Daily station reports are unavailable.").is_some());

        ui.click("Demo data");
        assert!(ui.find(UNAVAILABLE).is_none());
        assert!(ui.find("This day vs average").is_some());
        let restored = ui.archive_day().instance().unwrap();
        assert_eq!(restored.date, saved.date);
        assert_eq!(restored.weather, saved.weather);
        assert!(ui.app.units == Units::Metric);

        ui.click("Home");
        assert!(ui.app.data_mode == DataMode::Demo);
        assert!(ui.find("Demo data").is_some());
        assert!(ui.find(UNAVAILABLE).is_none());
        ui.click("Seattle");
        assert!(ui.archive_day().is_today());
    }
}
