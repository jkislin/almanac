//! Optional reference lines for the same calendar day. Forecasts are not observations.

use super::{Axes, Series};
use crate::{
    archive::{DayHistory, Instance, Units},
    theme,
};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui};

#[derive(Clone, Copy)]
pub(crate) enum Overlay {
    Baseline,
    RollingAverage,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Overlays {
    baseline: bool,
    rolling_average: bool,
}

impl Overlays {
    pub(crate) fn set(&mut self, overlay: Overlay, enabled: bool) {
        match overlay {
            Overlay::Baseline => self.baseline = enabled,
            Overlay::RollingAverage => self.rolling_average = enabled,
        }
    }
}

#[derive(Default)]
pub(super) struct ReferenceLines {
    high: TemperatureLines,
    low: TemperatureLines,
}

#[derive(Default)]
struct TemperatureLines {
    baseline: Option<f64>,
    rolling_average: Vec<(i32, f64)>,
}

impl ReferenceLines {
    pub(super) fn new(history: Option<&DayHistory>, overlays: Overlays) -> Self {
        let Some(history) = history else {
            return Self::default();
        };
        let baseline = history.baseline.filter(|_| overlays.baseline);
        let [highs, lows] = if overlays.rolling_average {
            centered_five_year_averages(history.instances())
        } else {
            [Vec::new(), Vec::new()]
        };
        Self {
            high: TemperatureLines {
                baseline: baseline.map(|baseline| baseline.high.average_c),
                rolling_average: highs,
            },
            low: TemperatureLines {
                baseline: baseline.map(|baseline| baseline.low.average_c),
                rolling_average: lows,
            },
        }
    }

    pub(super) fn paint(
        &self,
        painter: &Painter,
        area: Rect,
        axes: &Axes,
        units: Units,
        series: [&Series; 2],
    ) {
        for (lines, series) in [&self.high, &self.low].into_iter().zip(series) {
            if let Some(value) = lines.baseline {
                let y = axes.temperature_y(units.convert_temperature(value));
                let line = [pos2(area.left(), y), pos2(area.right(), y)];
                paint_baseline(painter, &line, series.color);
            }
            let mut start = 0;
            // A gap never becomes an invented average point or a line joining two smoothed runs.
            for end in 1..=lines.rolling_average.len() {
                if end < lines.rolling_average.len()
                    && lines.rolling_average[end].0 == lines.rolling_average[end - 1].0 + 1
                {
                    continue;
                }
                let points: Vec<_> = lines.rolling_average[start..end]
                    .iter()
                    .map(|&(year, degrees)| {
                        pos2(
                            axes.year_x(year),
                            axes.temperature_y(units.convert_temperature(degrees)),
                        )
                    })
                    .collect();
                paint_rolling_average(painter, &points, series.color);
                start = end;
            }
        }
    }

    pub(super) fn legend(&self, ui: &mut Ui) {
        if self.high.baseline.is_some() || self.low.baseline.is_some() {
            legend_sample(ui, "Baseline average", paint_baseline);
        }
        if !self.high.rolling_average.is_empty() || !self.low.rolling_average.is_empty() {
            legend_sample(ui, "5-year average", paint_rolling_average);
        }
    }

    pub(super) fn no_baseline(&self, overlays: Overlays) -> bool {
        overlays.baseline && self.high.baseline.is_none() && self.low.baseline.is_none()
    }

    pub(super) fn no_rolling_average(&self, overlays: Overlays) -> bool {
        overlays.rolling_average
            && self.high.rolling_average.is_empty()
            && self.low.rolling_average.is_empty()
    }
}

pub(super) fn controls(ui: &mut Ui, current: Overlays) -> Option<(Overlay, bool)> {
    let mut baseline = current.baseline;
    let mut rolling_average = current.rolling_average;
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut baseline, "Baseline averages")
            .on_hover_text("Show the mean high and low for this calendar day across observed 1991–2020 readings.")
            .changed()
        {
            return Some((Overlay::Baseline, baseline));
        }
        if ui.checkbox(&mut rolling_average, "5-year rolling averages")
            .on_hover_text("For each observed year, average available readings within two calendar years on either side. Each point needs at least three readings. Forecasts are excluded.")
            .changed()
        {
            return Some((Overlay::RollingAverage, rolling_average));
        }
        None
    }).inner
}

fn paint_baseline(painter: &Painter, line: &[Pos2], color: Color32) {
    painter.extend(Shape::dashed_line(
        line,
        Stroke::new(1.0_f32, color),
        5.0,
        4.0,
    ));
}

fn paint_rolling_average(painter: &Painter, line: &[Pos2], color: Color32) {
    if let [point] = line {
        painter.circle_stroke(*point, 3.5, Stroke::new(1.8_f32, color));
    } else {
        painter.extend(Shape::dashed_line(
            line,
            Stroke::new(2.5_f32, color),
            11.0,
            3.0,
        ));
    }
}

fn legend_sample(ui: &mut Ui, label: &str, paint: impl FnOnce(&Painter, &[Pos2], Color32)) {
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (rect, _) = ui.allocate_exact_size(vec2(22.0, 12.0), Sense::hover());
        paint(
            ui.painter(),
            &[rect.left_center(), rect.right_center()],
            colors.muted,
        );
        ui.label(theme::text(label, theme::strong(11.5), colors.muted));
    });
}

/// A centered five-calendar-year window, evaluated only on years that have a reading.
/// The ends and gaps use available observations, provided at least three years contribute.
fn centered_five_year_averages(instances: &[Instance]) -> [Vec<(i32, f64)>; 2] {
    let (mut highs, mut lows) = (Vec::new(), Vec::new());
    // At most two entries on either side can be within two years in a newest-first archive.
    for (index, instance) in instances.iter().enumerate().rev() {
        let year = instance.year();
        let neighbors = &instances[index.saturating_sub(2)..(index + 3).min(instances.len())];
        let (mut high, mut low, mut count) = (0.0, 0.0, 0);
        for neighbor in neighbors {
            if (neighbor.year() - year).abs() <= 2 {
                high += neighbor.weather.high_c;
                low += neighbor.weather.low_c;
                count += 1;
            }
        }
        if count >= 3 {
            highs.push((year, high / f64::from(count)));
            lows.push((year, low / f64::from(count)));
        }
    }
    [highs, lows]
}

#[cfg(test)]
mod tests;
