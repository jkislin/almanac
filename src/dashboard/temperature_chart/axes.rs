//! Chart scales, tick spacing and gridlines. No weather or input handling.

use crate::theme::{self, Palette};
use eframe::egui::{lerp, pos2, vec2, Align2, Painter, Rect, Stroke};
use std::ops::RangeInclusive;

/// Maps calendar years and temperatures (in display units) to plot coordinates.
pub(super) struct Axes {
    area: Rect,
    first_year: i32,
    last_year: i32,
    bottom_tick: f64,
    top_tick: f64,
    degree_step: f64,
}

impl Axes {
    pub(super) fn new(
        area: Rect,
        years: RangeInclusive<i32>,
        degrees: RangeInclusive<f64>,
    ) -> Self {
        let (&low, &high) = (degrees.start(), degrees.end());
        let degree_step = tick_step(((high - low) / 5.0).max(1.0));
        // Leave room between the most extreme readings and the edge of the chart.
        let padding = degree_step * 0.15;
        Self {
            area,
            first_year: *years.start(),
            last_year: *years.end(),
            bottom_tick: ((low - padding) / degree_step).floor() * degree_step,
            top_tick: ((high + padding) / degree_step).ceil() * degree_step,
            degree_step,
        }
    }

    pub(super) fn year_x(&self, year: i32) -> f32 {
        if self.first_year == self.last_year {
            return self.area.center().x;
        }
        let fraction = (year - self.first_year) as f32 / (self.last_year - self.first_year) as f32;
        lerp(self.area.left()..=self.area.right(), fraction)
    }

    pub(super) fn temperature_y(&self, degrees: f64) -> f32 {
        let fraction = (degrees - self.bottom_tick) / (self.top_tick - self.bottom_tick);
        lerp(self.area.bottom()..=self.area.top(), fraction as f32)
    }

    /// The nearest year at this screen position, even if it has no instance.
    pub(super) fn year_at(&self, x: f32) -> i32 {
        let fraction = ((x - self.area.left()) / self.area.width()).clamp(0.0, 1.0);
        self.first_year + (fraction * (self.last_year - self.first_year) as f32).round() as i32
    }

    pub(super) fn draw(&self, painter: &Painter, degree_unit: &str, colors: &Palette) {
        self.draw_temperature_axis(painter, degree_unit, colors);
        self.draw_year_axis(painter, colors);
    }

    fn draw_temperature_axis(&self, painter: &Painter, degree_unit: &str, colors: &Palette) {
        let area = self.area;
        painter.rect_filled(area, 3, colors.paper);
        painter.text(
            area.left_top() - vec2(8.0, 16.0),
            Align2::RIGHT_CENTER,
            degree_unit,
            theme::strong(12.0),
            colors.muted,
        );
        let tick_count = ((self.top_tick - self.bottom_tick) / self.degree_step).round() as usize;
        for tick in 0..=tick_count {
            let degrees = self.bottom_tick + tick as f64 * self.degree_step;
            let y = self.temperature_y(degrees);
            painter.hline(area.x_range(), y, Stroke::new(1.0_f32, colors.line));
            painter.text(
                pos2(area.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                (degrees as i32).to_string(),
                theme::sans(11.0),
                colors.muted,
            );
        }
    }

    fn draw_year_axis(&self, painter: &Painter, colors: &Palette) {
        for year in self.labelled_years() {
            let x = self.year_x(year);
            painter.vline(
                x,
                self.area.top()..=self.area.bottom() + 4.0,
                Stroke::new(1.0_f32, colors.line),
            );
            painter.text(
                pos2(x, self.area.bottom() + 7.0),
                Align2::CENTER_TOP,
                year.to_string(),
                theme::sans(11.0),
                colors.muted,
            );
        }
    }

    /// Label both endpoints and leave space around the labels for round-numbered years between.
    fn labelled_years(&self) -> Vec<i32> {
        const MIN_LABEL_GAP: f32 = 42.0;
        let label_slots = (self.area.width() / 78.0).floor().max(2.0);
        let wanted_step = f64::from(self.last_year - self.first_year) / f64::from(label_slots);
        let step = tick_step(wanted_step.max(1.0)) as i32;
        let mut years = vec![self.first_year];
        let mut previous_x = self.year_x(self.first_year);
        let end_x = self.year_x(self.last_year);
        for year in self.first_year + 1..self.last_year {
            let x = self.year_x(year);
            if year.rem_euclid(step) == 0
                && x - previous_x >= MIN_LABEL_GAP
                && end_x - x >= MIN_LABEL_GAP
            {
                years.push(year);
                previous_x = x;
            }
        }
        if self.last_year != self.first_year {
            years.push(self.last_year);
        }
        years
    }
}

/// A readable 1, 2 or 5 (times a power of ten) step that is at least `wanted`.
fn tick_step(wanted: f64) -> f64 {
    let magnitude = 10_f64.powf(wanted.log10().floor());
    let scaled = wanted / magnitude;
    let multiple = if scaled <= 1.0 {
        1.0
    } else if scaled <= 2.0 {
        2.0
    } else if scaled <= 5.0 {
        5.0
    } else {
        10.0
    };
    magnitude * multiple
}
