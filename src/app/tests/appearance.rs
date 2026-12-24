//! Switching and rendering the light and dark themes.

use super::harness::UiTest;
use crate::theme::Palette;
use eframe::egui::{Color32, Key, Modifiers, Theme};
use std::collections::HashSet;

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
    ui.search_for("San");
    colors.extend(ui.painted_colors());
    ui.key(Key::Escape, Modifiers::NONE);
    ui.click("Seattle");
    colors.extend(ui.painted_colors());
    ui.click("Aug");
    colors.extend(ui.painted_colors());
    ui.click("Feb");
    ui.scroll_to_history();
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
            let mut ui = UiTest::with_history(width, height);
            ui.system_theme = Some(theme);
            ui.frame(vec![], Modifiers::NONE);
            let painted = colors_painted_on_a_tour(&mut ui);

            // The tour really did paint with this theme's colors...
            for color in [
                own.paper,
                own.card,
                own.ink,
                own.green,
                own.midpoint,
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
