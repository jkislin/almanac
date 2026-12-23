//! Home, the supported city list, and behavior when weather data are unavailable.

use super::harness::UiTest;
use crate::{catalog::PLACES, theme::Palette};
use eframe::egui::{Key, Modifiers};

#[test]
fn home_has_the_requested_copy_and_only_the_search_and_map() {
    for (width, height) in [(1280.0, 810.0), (440.0, 560.0)] {
        let ui = UiTest::new(width, height);
        assert!(ui.app.selection.is_none());
        assert!(ui.find("Is today's weather normal?").is_some());
        assert!(ui.find("See what today's date was like in previous years, and how far today differs from the average").is_some());
        assert!(ui.find("Find a city…").is_some());
        for label in [
            "INSIDE ALNOMAC",
            "Temperature extremes",
            "What’s typical",
            "This day in other years",
            "Demo data",
            "Real data",
        ] {
            assert!(ui.find(label).is_none(), "{label} at {width}px");
        }
    }
}

#[test]
fn home_suggests_and_maps_each_supported_city() {
    let ui = UiTest::new(1280.0, 810.0);
    assert!(ui.find("Explore the map").is_some());
    assert!(ui.find("6 CITIES").is_some());
    assert_eq!(
        ui.circles(3.1)
            .into_iter()
            .filter(|pin| pin.fill == Palette::LIGHT.green)
            .count(),
        PLACES.len()
    );
    for place in PLACES {
        assert!(ui.find(place.city).is_some());
    }
    assert!(ui.find("Tokyo").is_none());
}

#[test]
fn an_unsupported_city_cannot_be_opened_from_search() {
    let mut ui = UiTest::new(1280.0, 810.0);
    ui.search_for("Tokyo");
    assert!(ui.find("No city matches that search.").is_some());
    ui.key(Key::Enter, Modifiers::NONE);
    assert!(ui.app.selection.is_none());
}

#[test]
fn a_missing_feed_does_not_prevent_browsing_or_supply_invented_readings() {
    for (width, height) in [(1280.0, 810.0), (440.0, 560.0)] {
        let mut ui = UiTest::new(width, height);
        assert!(ui.find("Unavailable").is_none());

        ui.click("Seattle");
        assert!(ui.find("Unavailable").is_some());
        assert!(ui.find("August 16th, 2026").is_some());
        assert!(ui.find("Today vs average").is_some());
        assert!(ui.find("No observed range").is_some());
        assert!(ui
            .find("The latest station temperature is unavailable.")
            .is_some());

        ui.search_for("San Diego");
        ui.key(Key::Enter, Modifiers::NONE);
        assert_eq!(ui.selected().place().id, "san");
        assert!(ui.selected().is_today());
    }
}
