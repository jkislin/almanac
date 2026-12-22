//! A headless driver for the app: feeds egui scripted input and reads back what was painted.

use crate::{app::Almanac, selection::Selection};
use chrono::{DateTime, TimeZone, Utc};
use eframe::egui::{
    accesskit::Role,
    epaint::{CircleShape, ColorMode, RectShape},
    pos2, vec2, Color32, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput,
    Rect, Shape, Theme, Vec2,
};
use std::collections::HashSet;

/// Runs `Almanac` frame by frame in a virtual window.
pub struct UiTest {
    pub app: Almanac,
    ctx: Context,
    pub size: Vec2,
    /// The app's clock. Tests may move it.
    pub now: DateTime<Utc>,
    /// The theme the operating system reports. `None` is a system that can't say, like this one.
    pub system_theme: Option<Theme>,
    /// Everything painted by the most recent frame.
    pub output: FullOutput,
}

impl UiTest {
    /// Starts the app in a window of the given size. The clock reads 2026-08-17 02:00 UTC, which is
    /// still the 16th in Seattle and already the 17th in Tokyo.
    pub fn new(width: f32, height: f32) -> Self {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut test = Self {
            app: Almanac::with_context(&ctx),
            ctx,
            size: vec2(width, height),
            now: Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap(),
            system_theme: None,
            output: FullOutput::default(),
        };
        test.frame(vec![], Modifiers::NONE);
        test.frame(vec![], Modifiers::NONE);
        test
    }

    /// Starts the app in a window tall enough to show a whole city page at this width, so tests can
    /// look at its lower sections without scrolling.
    pub fn tall(width: f32) -> Self {
        Self::new(width, 2400.0)
    }

    /// Runs one frame with the given input events.
    pub fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.output = self.ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                events,
                modifiers,
                system_theme: self.system_theme,
                ..RawInput::default()
            },
            |ctx| self.app.show(ctx, self.now),
        );
    }

    /// The theme the app is showing.
    pub fn theme(&self) -> Theme {
        self.ctx.theme()
    }

    /// The center of the first painted text equal to `label` that is not clipped away.
    pub fn find(&self, label: &str) -> Option<Pos2> {
        self.text_positions(label).next()
    }

    /// The center of the button with the accessible name `label`. Unlike [`Self::find`] this also
    /// finds buttons that show an icon instead of text.
    pub fn find_button(&self, label: &str) -> Option<Pos2> {
        let update = self.output.platform_output.accesskit_update.as_ref()?;
        update.nodes.iter().find_map(|(_, node)| {
            if node.role() != Role::Button || node.label() != Some(label) {
                return None;
            }
            let bounds = node.bounds()?;
            Some(pos2(
                ((bounds.x0 + bounds.x1) / 2.0) as f32,
                ((bounds.y0 + bounds.y1) / 2.0) as f32,
            ))
        })
    }

    /// The centers of all visible painted text equal to `label`.
    pub fn text_positions(&self, label: &str) -> impl Iterator<Item = Pos2> + '_ {
        let label = label.to_owned();
        self.output
            .shapes
            .iter()
            .filter_map(move |shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == label => {
                    let center = text.visual_bounding_rect().center();
                    shape.clip_rect.contains(center).then_some(center)
                }
                _ => None,
            })
    }

    /// The font size and color of the visible text equal to `label` inside `bounds`.
    pub fn text_style_in(&self, label: &str, bounds: Rect) -> (f32, Color32) {
        self.output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == label => {
                    let center = text.visual_bounding_rect().center();
                    let format = &text.galley.job.sections[0].format;
                    (shape.clip_rect.contains(center) && bounds.contains(center))
                        .then_some((format.font_id.size, format.color))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no visible text {label:?} inside {bounds:?}"))
    }

    /// The smallest painted background at this point, such as a record card inside its group.
    pub fn background_at(&self, at: Pos2) -> &RectShape {
        self.output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Rect(rect)
                    if rect.fill != Color32::TRANSPARENT && rect.rect.contains(at) =>
                {
                    Some(rect)
                }
                _ => None,
            })
            .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
            .expect("a painted background")
    }

    /// All painted circles with the given radius.
    pub fn circles(&self, radius: f32) -> Vec<CircleShape> {
        self.output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Circle(circle) if (circle.radius - radius).abs() < 0.01 => Some(*circle),
                _ => None,
            })
            .collect()
    }

    /// Every solid color the most recent frame painted: fills, outlines, lines and text.
    pub fn painted_colors(&self) -> HashSet<Color32> {
        fn collect(shape: &Shape, colors: &mut HashSet<Color32>) {
            match shape {
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, colors)),
                Shape::Circle(circle) => colors.extend([circle.fill, circle.stroke.color]),
                Shape::Rect(rect) => colors.extend([rect.fill, rect.stroke.color]),
                Shape::LineSegment { stroke, .. } => {
                    colors.insert(stroke.color);
                }
                Shape::Path(path) => {
                    colors.insert(path.fill);
                    if let ColorMode::Solid(color) = path.stroke.color {
                        colors.insert(color);
                    }
                }
                Shape::Text(text) => {
                    for section in &text.galley.job.sections {
                        colors.insert(text.override_text_color.unwrap_or(section.format.color));
                    }
                }
                Shape::Mesh(mesh) => colors.extend(mesh.vertices.iter().map(|vertex| vertex.color)),
                _ => {}
            }
        }
        let mut colors = HashSet::new();
        for clipped in &self.output.shapes {
            collect(&clipped.shape, &mut colors);
        }
        colors
    }

    /// Clicks the visible text `label`, then lets the screen settle.
    pub fn click(&mut self, label: &str) {
        let position = self
            .find(label)
            .unwrap_or_else(|| panic!("missing visible {label:?}"));
        self.click_at(position);
    }

    /// Clicks the button with the accessible name `label`.
    pub fn click_button(&mut self, label: &str) {
        let position = self
            .find_button(label)
            .unwrap_or_else(|| panic!("missing button {label:?}"));
        self.click_at(position);
    }

    pub fn click_at(&mut self, position: Pos2) {
        self.hover(position);
        for pressed in [true, false] {
            self.frame(
                vec![Event::PointerButton {
                    pos: position,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                Modifiers::NONE,
            );
        }
        self.frame(vec![], Modifiers::NONE);
    }

    pub fn hover(&mut self, position: Pos2) {
        self.frame(vec![Event::PointerMoved(position)], Modifiers::NONE);
    }

    pub fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(
                vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                modifiers,
            );
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_owned())], Modifiers::NONE);
    }

    /// Presses ⌘K to focus the search box and types `query` into it.
    pub fn search_for(&mut self, query: &str) {
        self.key(Key::K, Modifiers::COMMAND);
        self.type_text(query);
    }

    /// The open city. Panics on the start page.
    pub fn selected(&self) -> &Selection {
        self.app.selection.as_ref().expect("a city is open")
    }
}
