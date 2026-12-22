//! The look of the app: colors, fonts, and the small styled pieces every screen builds on.

mod palette;
#[cfg(test)]
mod tests;

pub(crate) use palette::{colors, MapColors, Palette, FOREST, ON_FOREST, ON_FOREST_MUTED};
#[cfg(test)]
pub(crate) use tests::contrast_ratio;

use eframe::egui::{
    self, vec2, Button, Color32, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    Response, RichText, Stroke, SystemTheme, Theme, Ui, ViewportCommand,
};
use std::sync::Arc;

const BODY_FONT: &str = "AtlasText";
const SEMIBOLD_FONT: &str = "AtlasStrong";
const DISPLAY_FONT: &str = "AtlasDisplay";

/// Installs the bundled fonts, the spacing, and the colors of both themes.
pub(crate) fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    install_style(ctx);
}

/// The bundled fonts are static, subsetted instances of Inter (`AtlasText`, `AtlasStrong`) and
/// Fraunces (`AtlasDisplay`).
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            BODY_FONT,
            include_bytes!("../assets/AtlasText.ttf").as_slice(),
        ),
        (
            SEMIBOLD_FONT,
            include_bytes!("../assets/AtlasStrong.ttf").as_slice(),
        ),
        (
            DISPLAY_FONT,
            include_bytes!("../assets/AtlasDisplay.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    let main = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    main.insert(0, BODY_FONT.to_owned());
    let fallback = main.clone();
    for name in [SEMIBOLD_FONT, DISPLAY_FONT] {
        let mut named = vec![name.to_owned()];
        named.extend(fallback.iter().cloned());
        fonts.families.insert(family(name), named);
    }
    ctx.set_fonts(fonts);
}

/// Sets up spacing and text sizes for both themes, then each theme's own colors.
fn install_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.text_styles.insert(egui::TextStyle::Body, sans(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, strong(13.0));
        style.spacing.item_spacing = vec2(8.0, 4.0);
        style.spacing.interact_size = vec2(32.0, 32.0);
        style.spacing.button_padding = vec2(10.0, 5.0);
        style.spacing.combo_height = 260.0;
    });
    for theme in [Theme::Light, Theme::Dark] {
        ctx.set_visuals_of(theme, Palette::visuals(theme));
    }
    // The app follows the system's theme. Until the window reports it, and where it can't be
    // detected (such as in tests), it is light.
    ctx.options_mut(|options| options.fallback_theme = Theme::Light);
}

/// Overrides the system preference for this session, including native window chrome.
pub(crate) fn set_window_theme(ctx: &egui::Context, theme: Theme) {
    ctx.set_theme(theme);
    let window_theme = match theme {
        Theme::Light => SystemTheme::Light,
        Theme::Dark => SystemTheme::Dark,
    };
    ctx.send_viewport_cmd(ViewportCommand::SetTheme(window_theme));
}

fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}

/// Body text.
pub(crate) fn sans(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Semibold text for labels and buttons.
pub(crate) fn strong(size: f32) -> FontId {
    FontId::new(size, family(SEMIBOLD_FONT))
}

/// The serif used for headlines and big numbers.
pub(crate) fn display(size: f32) -> FontId {
    FontId::new(size, family(DISPLAY_FONT))
}

pub(crate) fn text(text: impl Into<String>, font: FontId, color: Color32) -> RichText {
    RichText::new(text).font(font).color(color)
}

/// Small, widely spaced capitals used as a section label.
pub(crate) fn kicker(text: impl Into<String>, color: Color32) -> RichText {
    self::text(text, strong(10.5), color).extra_letter_spacing(1.25)
}

/// A rounded panel with a thin border, in the card color.
pub(crate) fn card(ui: &Ui) -> Frame {
    let colors = colors(ui);
    Frame::new()
        .fill(colors.card)
        .stroke(Stroke::new(1.0, colors.line))
        .corner_radius(12)
}

/// A small button; highlighted when `selected`.
pub(crate) fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let ink = colors(ui).ink;
    colored_chip(ui, label, selected, ink)
}

/// A [`chip`] with a custom text color when it isn't selected.
pub(crate) fn colored_chip(ui: &mut Ui, label: &str, selected: bool, color: Color32) -> Response {
    let colors = colors(ui);
    let mut button = Button::new(text(
        label,
        strong(12.0),
        if selected { colors.green } else { color },
    ));
    if selected {
        button = button
            .fill(colors.mint)
            .stroke(Stroke::new(1.0, colors.green));
    }
    ui.add(button.corner_radius(7))
}

/// A small non-interactive label on a colored background.
pub(crate) fn badge(ui: &mut Ui, label: RichText, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(7)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(label);
        });
}

/// A thin horizontal divider across the available width.
pub(crate) fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, colors(ui).line),
    );
}
