//! A headless driver for the app: feeds egui scripted input and reads back what was painted.

use crate::{
    app::Alnomac,
    archive::{CalendarDay, DailyArchive, Instance, TemperatureHistory},
    selection::Selection,
    weather_data::WeatherData,
};
use chrono::{DateTime, Datelike, TimeZone, Utc};
use eframe::egui::{
    Color32, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    Shape, Theme, Vec2,
    accesskit::Role,
    epaint::{CircleShape, ColorMode, RectShape, TextShape},
    pos2, vec2,
};
use std::collections::HashSet;

use super::fixtures;

/// Runs `Alnomac` frame by frame in a virtual window.
pub struct UiTest {
    pub app: Alnomac,
    ctx: Context,
    pub size: Vec2,
    /// The app's clock. Tests may move it.
    pub now: DateTime<Utc>,
    input_time: f64,
    /// The theme the operating system reports. `None` is a system that can't say, like this one.
    pub system_theme: Option<Theme>,
    /// Everything painted by the most recent frame.
    pub output: FullOutput,
}

impl UiTest {
    /// Starts the app in a window of the given size. The clock reads 2026-08-17 02:00 UTC, which is
    /// still the 16th in the supported cities.
    pub fn new(width: f32, height: f32) -> Self {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut test = Self {
            app: Alnomac::with_context(&ctx, WeatherData::offline()),
            ctx,
            size: vec2(width, height),
            now: Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap(),
            input_time: 0.0,
            system_theme: None,
            output: FullOutput::default(),
        };
        test.frame(vec![], Modifiers::NONE);
        test.frame(vec![], Modifiers::NONE);
        test
    }

    /// Starts the app with known station reports, without contacting the providers.
    pub fn with_history(width: f32, height: f32) -> Self {
        let mut test = Self::new(width, height);
        fixtures::load_history(&mut test.app.weather, test.now);
        test
    }

    /// Tall enough to inspect the whole city page without scrolling.
    pub fn tall_with_history(width: f32) -> Self {
        Self::with_history(width, 2400.0)
    }

    /// Runs one frame with the given input events.
    pub fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.input_time += 1.0 / 60.0;
        self.output = self.ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.input_time),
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
    pub fn text_positions<'a>(&'a self, label: &'a str) -> impl Iterator<Item = Pos2> + 'a {
        self.visible_text()
            .filter(move |(text, _)| text.galley.job.text == label)
            .map(|(_, center)| center)
    }

    fn visible_text(&self) -> impl Iterator<Item = (&TextShape, Pos2)> {
        self.output.shapes.iter().filter_map(|shape| {
            let Shape::Text(text) = &shape.shape else {
                return None;
            };
            let center = text.visual_bounding_rect().center();
            shape.clip_rect.contains(center).then_some((text, center))
        })
    }

    /// The smallest painted background at this point, such as a table inside a card.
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

    /// Scroll the pane under the pointer, just as a wheel or trackpad would.
    pub fn scroll_at(&mut self, position: Pos2, delta_y: f32) {
        self.hover(position);
        self.frame(
            vec![Event::MouseWheel {
                unit: eframe::egui::MouseWheelUnit::Point,
                delta: vec2(0.0, delta_y),
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
        // Let egui's smoothed wheel delta settle before inspecting the viewport.
        for _ in 0..12 {
            self.frame(vec![], Modifiers::NONE);
        }
    }

    /// Open the numeric year selector near the top of the city page.
    pub fn choose_year(&mut self, year: i32) {
        let current = self
            .app
            .displayed_selection()
            .unwrap()
            .period()
            .year()
            .to_string();
        self.click(&current);
        // The plot can show the same year behind the open menu.
        let choice = self
            .text_positions(&year.to_string())
            .last()
            .expect("year in the date menu");
        self.click_at(choice);
    }

    pub fn choose_day(&mut self, day: u32) {
        let current = self.selected().date().day().to_string();
        self.click(&current);
        self.click(&day.to_string());
    }

    /// Move the page to the chart.
    pub fn scroll_to_history(&mut self) {
        let target = (self.size.y - 390.0).clamp(115.0, 170.0);
        for _ in 0..15 {
            let title = self.find("Temperature history");
            let distance = title.map_or(100.0, |title| (title.y - target).min(100.0));
            if distance <= 1.0 {
                return;
            }
            self.scroll_at(pos2(self.size.x - 17.0, self.size.y / 2.0), -distance);
            if title.is_some() && self.find("Temperature history") == title {
                return; // The outer page is already at its scroll limit.
            }
        }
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

    /// The primary-station archive loaded by `with_history`.
    pub fn archive(&self) -> &DailyArchive {
        let selection = self.selected();
        self.app
            .weather
            .station_weather(&selection.place().station, selection.today())
            .archive()
            .value()
            .expect("fixture archive is loaded")
    }

    pub fn observed_instances(&self) -> Vec<Instance> {
        let archive = self.archive();
        CalendarDay::from(self.selected().date())
            .dates_between(
                self.selected().first_date(),
                self.selected().today().pred_opt().unwrap(),
            )
            .filter_map(|date| {
                archive.get(&date).map(|&weather| Instance {
                    year: date.year(),
                    weather,
                })
            })
            .collect()
    }

    pub fn history(&self) -> TemperatureHistory {
        TemperatureHistory::from_instances(&self.observed_instances())
            .expect("observations for the selected calendar day")
    }
}
