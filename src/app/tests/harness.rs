//! A headless driver for the app: feeds egui scripted input and reads back what was painted.

use crate::{app::Almanac, selection::Selection};
use chrono::{DateTime, TimeZone, Utc};
use eframe::egui::{
    epaint::CircleShape, vec2, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2,
    RawInput, Rect, Shape, Vec2,
};

/// Runs `Almanac` frame by frame in a virtual window.
pub struct UiTest {
    pub app: Almanac,
    ctx: Context,
    pub size: Vec2,
    /// The app's clock. Tests may move it.
    pub now: DateTime<Utc>,
    /// Everything painted by the most recent frame.
    pub output: FullOutput,
}

impl UiTest {
    /// Starts the app in a window of the given size. The clock reads 2026-08-17 02:00 UTC, which is
    /// still the 16th in Seattle and already the 17th in Tokyo.
    pub fn new(width: f32, height: f32) -> Self {
        let ctx = Context::default();
        let mut test = Self {
            app: Almanac::with_context(&ctx),
            ctx,
            size: vec2(width, height),
            now: Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap(),
            output: FullOutput::default(),
        };
        test.frame(vec![], Modifiers::NONE);
        test.frame(vec![], Modifiers::NONE);
        test
    }

    /// Runs one frame with the given input events.
    pub fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.output = self.ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                events,
                modifiers,
                ..RawInput::default()
            },
            |ctx| self.app.show(ctx, self.now),
        );
    }

    /// The center of the first painted text equal to `label` that is not clipped away.
    pub fn find(&self, label: &str) -> Option<Pos2> {
        self.text_positions(label).next()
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

    /// The font size of the visible text equal to `label` that is nearest to `anchor`.
    pub fn font_size_near(&self, label: &str, anchor: Pos2) -> f32 {
        self.output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == label => {
                    let center = text.visual_bounding_rect().center();
                    let size = text.galley.job.sections[0].format.font_id.size;
                    shape.clip_rect.contains(center).then_some((center, size))
                }
                _ => None,
            })
            .min_by(|a, b| a.0.distance(anchor).total_cmp(&b.0.distance(anchor)))
            .unwrap_or_else(|| panic!("no visible text {label:?}"))
            .1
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

    /// Clicks the visible text `label`, then lets the screen settle.
    pub fn click(&mut self, label: &str) {
        let position = self
            .find(label)
            .unwrap_or_else(|| panic!("missing visible {label:?}"));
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
