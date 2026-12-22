use super::{install, Palette, FOREST, ON_FOREST, ON_FOREST_MUTED};
use eframe::egui::{Color32, Context, Theme};

/// The WCAG contrast ratio of two colors: 1 for identical colors, 21 for black on white.
pub(crate) fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    fn luminance(color: Color32) -> f32 {
        let linear = |channel: u8| {
            let value = f32::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn text_is_legible_in_both_themes() {
    for (name, palette) in [("light", &Palette::LIGHT), ("dark", &Palette::DARK)] {
        let text_on_background = [
            ("ink on the page", palette.ink, palette.paper),
            ("ink on cards", palette.ink, palette.card),
            ("ink on the pale accent", palette.ink, palette.mint),
            ("muted text on the page", palette.muted, palette.paper),
            ("muted text on cards", palette.muted, palette.card),
            ("the accent on cards", palette.green, palette.card),
            ("the accent on the page", palette.green, palette.paper),
            ("the accent on the pale accent", palette.green, palette.mint),
            ("warm on its tint", palette.hot, palette.hot_tint),
            ("cool on its tint", palette.cold, palette.cold_tint),
            ("wet on its tint", palette.wet, palette.wet_tint),
            ("warm on cards", palette.hot, palette.card),
            ("cool on cards", palette.cold, palette.card),
            ("warm on the chart", palette.hot, palette.paper),
            ("cool on the chart", palette.cold, palette.paper),
        ];
        for (what, text, background) in text_on_background {
            let ratio = contrast_ratio(text, background);
            assert!(
                ratio >= 4.5,
                "{name} theme: {what} has contrast {ratio:.1}, below 4.5"
            );
        }
    }
}

#[test]
fn the_forest_panels_keep_their_text_legible() {
    for text in [ON_FOREST, ON_FOREST_MUTED] {
        assert!(contrast_ratio(text, FOREST) >= 4.5);
    }
}

#[test]
fn the_map_can_be_read_in_both_themes() {
    for (name, palette) in [("light", &Palette::LIGHT), ("dark", &Palette::DARK)] {
        let map = &palette.map;
        // The ocean names are faint on purpose, but not illegible.
        let names = contrast_ratio(map.ocean_names, map.water);
        assert!(
            names >= 4.0,
            "{name} theme: ocean names have contrast {names:.1}"
        );
        // Land stands out from water, and the map from the card around it.
        assert!(
            contrast_ratio(map.land, map.water) >= 1.15,
            "{name} theme: land vs water"
        );
        assert!(
            contrast_ratio(map.water, palette.card) >= 1.1,
            "{name} theme: map vs card"
        );
    }
}

#[test]
fn both_themes_get_the_app_style_whatever_the_system_reports() {
    // egui keeps one style per theme and picks by the system's theme, which isn't known until the
    // window opens. Styling only the active one left a light-mode system with egui's own widgets.
    let ctx = Context::default();
    install(&ctx);
    for (theme, palette) in [
        (Theme::Light, &Palette::LIGHT),
        (Theme::Dark, &Palette::DARK),
    ] {
        let visuals = &ctx.style_of(theme).visuals;
        assert_eq!(visuals.panel_fill, palette.paper, "{theme:?} page");
        assert_eq!(
            visuals.widgets.inactive.bg_fill, palette.card,
            "{theme:?} buttons"
        );
        assert_eq!(visuals.dark_mode, theme == Theme::Dark, "{theme:?} flag");
        assert_eq!(
            Palette::for_visuals(visuals).ink,
            palette.ink,
            "{theme:?} palette"
        );
    }
    // Where the system can't say which it prefers, the app is light.
    assert_eq!(ctx.theme(), Theme::Light);
}
