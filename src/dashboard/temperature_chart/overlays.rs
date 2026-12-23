//! Optional reference lines for the same calendar day. Forecasts are not observations.

use super::{Axes, HistoryEntries, Series};
use crate::{
    archive::{Units, BASELINE_YEARS},
    theme,
};
use chrono::Datelike;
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
    pub(super) fn new(display: &HistoryEntries, series: [&Series; 2], overlays: Overlays) -> Self {
        let for_series = |series: &Series| {
            let observed = || {
                display
                    .entries()
                    .iter()
                    .filter(|entry| !entry.reading.is_forecast())
                    .filter_map(|entry| {
                        (series.celsius)(entry.reading).map(|value| (entry.date.year(), value))
                    })
            };
            let baseline = if overlays.baseline {
                mean(
                    observed()
                        .filter(|(year, _)| BASELINE_YEARS.contains(year))
                        .map(|(_, value)| value),
                )
            } else {
                None
            };
            let rolling_average = if overlays.rolling_average {
                centered_five_year_average(&observed().collect::<Vec<_>>())
            } else {
                Vec::new()
            };
            TemperatureLines {
                baseline,
                rolling_average,
            }
        };
        Self {
            high: for_series(series[0]),
            low: for_series(series[1]),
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
    let dashed = Shape::dashed_line(line, Stroke::new(2.5_f32, color), 11.0, 3.0);
    if let [point] = line {
        painter.circle_stroke(*point, 3.5, Stroke::new(1.8_f32, color));
    } else {
        painter.extend(dashed);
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

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
    (count != 0).then(|| sum / f64::from(count))
}

/// A centered five-calendar-year window, evaluated only on years that have a reading.
/// The ends and gaps use available observations, provided at least three years contribute.
/// The input is newest first, like the history table.
fn centered_five_year_average(readings: &[(i32, f64)]) -> Vec<(i32, f64)> {
    readings
        .iter()
        .rev()
        .filter_map(|&(year, _)| {
            let (sum, count) = readings
                .iter()
                .filter(|&&(neighbor, _)| (neighbor - year).abs() <= 2)
                .fold((0.0, 0), |(sum, count), &(_, value)| {
                    (sum + value, count + 1)
                });
            (count >= 3).then(|| (year, sum / f64::from(count)))
        })
        .collect()
}

#[cfg(test)]
mod tests;
