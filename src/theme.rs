use eframe::egui::{
    self, pos2, vec2, Align, Button, Color32, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Frame, Layout, Margin, Painter, Pos2, Rect, Response, RichText, Shadow, Stroke, Ui,
    UiBuilder, Visuals,
};
use std::{ops::Range, sync::Arc};

pub const PAPER: Color32 = Color32::from_rgb(246, 245, 238);
pub const CARD: Color32 = Color32::from_rgb(255, 254, 249);
pub const INK: Color32 = Color32::from_rgb(30, 48, 38);
pub const MUTED: Color32 = Color32::from_rgb(81, 100, 87);
pub const LINE: Color32 = Color32::from_rgb(217, 224, 211);
pub const GREEN: Color32 = Color32::from_rgb(38, 93, 70);
pub const MINT: Color32 = Color32::from_rgb(230, 238, 225);
pub const DARK: Color32 = Color32::from_rgb(26, 55, 44);
pub const LIGHT: Color32 = Color32::from_rgb(250, 248, 232);
pub const LIGHT_MUTED: Color32 = Color32::from_rgb(193, 211, 196);
pub const HOT: Color32 = Color32::from_rgb(143, 64, 47);
pub const COLD: Color32 = Color32::from_rgb(48, 90, 117);
pub const WET: Color32 = Color32::from_rgb(58, 99, 73);

pub fn install(ctx: &egui::Context) {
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

pub fn sans(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn strong(size: f32) -> FontId {
    FontId::new(size, family("AtlasStrong"))
}

pub fn display(size: f32) -> FontId {
    FontId::new(size, family("AtlasDisplay"))
}

pub fn text(text: impl Into<String>, font: FontId, color: Color32) -> RichText {
    RichText::new(text).font(font).color(color)
}

pub fn kicker(text: impl Into<String>, color: Color32) -> RichText {
    self::text(text, strong(10.5), color).extra_letter_spacing(1.25)
}

pub fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(12)
}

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

pub fn badge(ui: &mut Ui, label: RichText, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(7)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(label);
        });
}

pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, LINE));
}

// Like egui's equal-width columns, but lets the reading column get more room.
pub fn columns<R>(ui: &mut Ui, fractions: &[f32], gap: f32, add: impl FnOnce(&mut [Ui]) -> R) -> R {
    let outer = ui.available_rect_before_wrap();
    let available = (outer.width() - gap * (fractions.len() - 1) as f32).max(0.0);
    let row_id = ui.next_auto_id();
    let mut x = outer.left();
    let mut children: Vec<_> = fractions
        .iter()
        .enumerate()
        .map(|(index, fraction)| {
            let width = available * fraction;
            let rect = Rect::from_x_y_ranges(x..=(x + width), outer.y_range());
            x += width + gap;
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(row_id.with(index))
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            child.set_width(width);
            child
        })
        .collect();
    let result = add(&mut children);
    let bottom = children
        .iter()
        .map(|child| child.min_rect().bottom())
        .fold(outer.top(), f32::max);
    ui.advance_cursor_after_rect(Rect::from_min_max(outer.min, pos2(outer.right(), bottom)));
    result
}

pub fn centered<R>(ui: &mut Ui, max_width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width().min(max_width);
    let gap = (ui.available_width() - width) * 0.5;
    let outer = ui.available_rect_before_wrap();
    let rect = Rect::from_x_y_ranges(
        (outer.left() + gap)..=(outer.right() - gap),
        outer.y_range(),
    );
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.set_width(width);
        add(ui)
    })
    .inner
}

pub fn lerp(range: Range<f32>, t: f32) -> f32 {
    range.start + (range.end - range.start) * t
}

#[derive(Clone, Copy)]
pub enum Icon {
    Search,
    Pin,
    Calendar,
    Up,
    Down,
    Drop,
    Clock,
    Plus,
    Minus,
    Fit,
    Close,
}

impl Icon {
    pub fn paint(self, painter: &Painter, center: Pos2, size: f32, color: Color32) {
        let scale = size / 20.0;
        let p = |x, y| center + vec2(x, y) * scale;
        let stroke = Stroke::new((1.6 * scale).max(1.0), color);
        let line = |x, y, u, v| painter.line_segment([p(x, y), p(u, v)], stroke);
        let path = |points: &[(f32, f32)]| {
            painter.add(egui::Shape::line(
                points.iter().map(|&(x, y)| p(x, y)).collect(),
                stroke,
            ));
        };
        match self {
            Self::Search => {
                painter.circle_stroke(p(-1.8, -1.8), 4.6 * scale, stroke);
                line(1.5, 1.5, 6.3, 6.3);
            }
            Self::Pin => {
                path(&[
                    (0.0, 7.5),
                    (-4.6, 1.1),
                    (-5.1, -2.6),
                    (-3.4, -5.5),
                    (0.0, -7.0),
                    (3.4, -5.5),
                    (5.1, -2.6),
                    (4.6, 1.1),
                    (0.0, 7.5),
                ]);
                painter.circle_stroke(p(0.0, -2.4), 1.55 * scale, stroke);
            }
            Self::Calendar => {
                painter.rect_stroke(
                    Rect::from_min_max(p(-7.0, -5.9), p(7.0, 7.0)),
                    2.0 * scale,
                    stroke,
                    egui::StrokeKind::Inside,
                );
                line(-6.5, -1.3, 6.5, -1.3);
                line(-3.5, -7.7, -3.5, -4.6);
                line(3.5, -7.7, 3.5, -4.6);
            }
            Self::Up => {
                line(0.0, 6.0, 0.0, -6.0);
                path(&[(-4.4, -1.5), (0.0, -6.0), (4.4, -1.5)]);
            }
            Self::Down => {
                line(0.0, -6.0, 0.0, 6.0);
                path(&[(-4.4, 1.5), (0.0, 6.0), (4.4, 1.5)]);
            }
            Self::Drop => {
                path(&[
                    (0.0, -7.1),
                    (4.5, -1.0),
                    (5.2, 2.0),
                    (3.8, 5.0),
                    (1.6, 6.5),
                    (-1.6, 6.5),
                    (-3.8, 5.0),
                    (-5.2, 2.0),
                    (-4.5, -1.0),
                    (0.0, -7.1),
                ]);
            }
            Self::Clock => {
                painter.circle_stroke(center, 6.7 * scale, stroke);
                path(&[(0.0, -4.2), (0.0, 0.0), (3.3, 1.6)]);
            }
            Self::Plus | Self::Minus => {
                line(-5.0, 0.0, 5.0, 0.0);
                if matches!(self, Self::Plus) {
                    line(0.0, -5.0, 0.0, 5.0);
                }
            }
            Self::Fit => {
                for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    path(&[(x * 2.0, y * 6.0), (x * 6.0, y * 6.0), (x * 6.0, y * 2.0)]);
                }
                painter.circle_filled(center, 1.2 * scale, color);
            }
            Self::Close => {
                line(-4.0, -4.0, 4.0, 4.0);
                line(4.0, -4.0, -4.0, 4.0);
            }
        }
    }
}

pub fn brand_mark(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 9, DARK);
    let center = rect.center();
    let r = rect.width() * 0.29;
    let p = |x: f32, y: f32| center + vec2(x, y) * r;
    painter.circle_stroke(center, r, Stroke::new(0.8, LIGHT_MUTED));
    painter.add(egui::Shape::convex_polygon(
        vec![
            p(0.0, -0.93),
            p(0.25, -0.17),
            p(0.9, 0.0),
            p(0.25, 0.17),
            p(0.0, 0.93),
            p(-0.25, 0.17),
            p(-0.9, 0.0),
            p(-0.25, -0.17),
        ],
        LIGHT,
        Stroke::NONE,
    ));
    painter.circle_filled(center, 1.6, DARK);
}
