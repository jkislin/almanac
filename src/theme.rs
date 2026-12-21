//! The look of the app: colors, fonts, and the small styled pieces every screen builds on.

use eframe::egui::{
    self, vec2, Button, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Margin, Response, RichText, Shadow, Stroke, Ui, Visuals,
};
use std::sync::Arc;

pub const PAPER: Color32 = Color32::from_rgb(246, 245, 238);
pub const CARD: Color32 = Color32::from_rgb(255, 254, 249);
pub const INK: Color32 = Color32::from_rgb(30, 48, 38);
pub const MUTED: Color32 = Color32::from_rgb(81, 100, 87);
pub const LINE: Color32 = Color32::from_rgb(217, 224, 211);
pub const GREEN: Color32 = Color32::from_rgb(38, 93, 70);
pub const MINT: Color32 = Color32::from_rgb(230, 238, 225);
/// Dark green panels, and the text colors that sit on them.
pub const DARK: Color32 = Color32::from_rgb(26, 55, 44);
pub const LIGHT: Color32 = Color32::from_rgb(250, 248, 232);
pub const LIGHT_MUTED: Color32 = Color32::from_rgb(193, 211, 196);
/// Warm, cool and wet accents for temperatures and rain.
pub const HOT: Color32 = Color32::from_rgb(143, 64, 47);
pub const COLD: Color32 = Color32::from_rgb(48, 90, 117);
pub const WET: Color32 = Color32::from_rgb(58, 99, 73);

/// Installs the bundled fonts and the app's colors and spacing.
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    install_style(ctx);
}

/// The bundled fonts are static, subsetted instances of Inter (`AtlasText`, `AtlasStrong`) and
/// Fraunces (`AtlasDisplay`).
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "AtlasText",
            include_bytes!("../assets/AtlasText.ttf").as_slice(),
        ),
        (
            "AtlasStrong",
            include_bytes!("../assets/AtlasStrong.ttf").as_slice(),
        ),
        (
            "AtlasDisplay",
            include_bytes!("../assets/AtlasDisplay.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    let main = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    main.insert(0, "AtlasText".to_owned());
    let fallback = main.clone();
    for name in ["AtlasStrong", "AtlasDisplay"] {
        let mut named = vec![name.to_owned()];
        named.extend(fallback.iter().cloned());
        fonts.families.insert(family(name), named);
    }
    ctx.set_fonts(fonts);
}

fn install_style(ctx: &egui::Context) {
    ctx.style_mut(|style| {
        style.text_styles.insert(egui::TextStyle::Body, sans(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, strong(13.0));
        style.spacing.item_spacing = vec2(8.0, 4.0);
        style.spacing.interact_size = vec2(32.0, 32.0);
        style.spacing.button_padding = vec2(10.0, 5.0);
        style.spacing.combo_height = 260.0;
        style.visuals = Visuals::light();
        let v = &mut style.visuals;
        v.override_text_color = Some(INK);
        v.panel_fill = PAPER;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(10);
        v.popup_shadow = Shadow {
            offset: [0, 5],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(25),
        };
        v.selection.bg_fill = MINT;
        v.selection.stroke = Stroke::new(1.0, GREEN);
        for (widget, bg, border) in [
            (&mut v.widgets.noninteractive, CARD, LINE),
            (&mut v.widgets.inactive, CARD, LINE),
            (&mut v.widgets.hovered, MINT, GREEN),
            (&mut v.widgets.active, MINT, GREEN),
            (&mut v.widgets.open, MINT, GREEN),
        ] {
            widget.bg_fill = bg;
            widget.weak_bg_fill = bg;
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.fg_stroke = Stroke::new(1.0, INK);
            widget.corner_radius = CornerRadius::same(7);
            widget.expansion = 0.0;
        }
    });
}

fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}

/// Body text.
pub fn sans(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Semibold text for labels and buttons.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, family("AtlasStrong"))
}

/// The serif used for headlines and big numbers.
pub fn display(size: f32) -> FontId {
    FontId::new(size, family("AtlasDisplay"))
}

pub fn text(text: impl Into<String>, font: FontId, color: Color32) -> RichText {
    RichText::new(text).font(font).color(color)
}

/// Small, widely spaced capitals used as a section label.
pub fn kicker(text: impl Into<String>, color: Color32) -> RichText {
    self::text(text, strong(10.5), color).extra_letter_spacing(1.25)
}

/// A white rounded panel with a thin border.
pub fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(12)
}

/// A small button; highlighted when `selected`.
pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let mut button = Button::new(text(
        label,
        strong(12.0),
        if selected { GREEN } else { INK },
    ));
    if selected {
        button = button.fill(MINT).stroke(Stroke::new(1.0, GREEN));
    }
    ui.add(button.corner_radius(7))
}

/// A small non-interactive label on a colored background.
pub fn badge(ui: &mut Ui, label: RichText, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(7)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(label);
        });
}

/// A thin horizontal divider across the available width.
pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, LINE));
}
