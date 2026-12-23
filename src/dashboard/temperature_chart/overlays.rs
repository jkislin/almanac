//! History chart controls and optional same-calendar-day baseline lines.

use super::{Axes, Series};
use crate::dashboard::HistoryView;
use crate::{
    archive::{Baseline, BaselinePeriod, TemperatureKind, Units},
    theme,
};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui};

fn paint_line(period: BaselinePeriod, painter: &Painter, line: &[Pos2], color: Color32) {
    let (length, gap) = match period {
        BaselinePeriod::Modern => (9.0, 4.0),
        BaselinePeriod::Historical => (2.0, 3.0),
    };
    painter.extend(Shape::dashed_line(
        line,
        Stroke::new(1.0_f32, color),
        length,
        gap,
    ));
}

#[derive(Clone, Copy)]
pub(crate) enum ChartLayer {
    Temperature(TemperatureKind),
    DailyReadings,
    Baseline(BaselinePeriod),
}

#[derive(Clone, Copy)]
pub(crate) struct ChartOptions {
    temperatures: [bool; TemperatureKind::ALL.len()],
    daily_readings: bool,
    baselines: [bool; BaselinePeriod::ALL.len()],
}

impl Default for ChartOptions {
    fn default() -> Self {
        Self {
            temperatures: [true; TemperatureKind::ALL.len()],
            daily_readings: true,
            baselines: [false; BaselinePeriod::ALL.len()],
        }
    }
}

impl ChartOptions {
    pub(crate) fn set(&mut self, layer: ChartLayer, enabled: bool) {
        match layer {
            ChartLayer::Temperature(kind) => self.temperatures[kind.index()] = enabled,
            ChartLayer::DailyReadings => self.daily_readings = enabled,
            ChartLayer::Baseline(period) => self.baselines[period as usize] = enabled,
        }
    }

    pub(super) fn enabled(self, layer: ChartLayer) -> bool {
        match layer {
            ChartLayer::Temperature(kind) => self.temperatures[kind.index()],
            ChartLayer::DailyReadings => self.daily_readings,
            ChartLayer::Baseline(period) => self.baselines[period as usize],
        }
    }
}

pub(super) struct ReferenceLines([Option<Baseline>; 2]);

impl ReferenceLines {
    pub(super) fn new(history: HistoryView<'_>, options: ChartOptions) -> Self {
        Self(BaselinePeriod::ALL.map(|period| {
            if options.enabled(ChartLayer::Baseline(period)) {
                history.baseline(period)
            } else {
                None
            }
        }))
    }

    pub(super) fn values<'a>(&'a self, series: &'a [Series]) -> impl Iterator<Item = f64> + 'a {
        self.0.iter().flatten().flat_map(|baseline| {
            series
                .iter()
                .map(|series| baseline.temperature(series.kind).average_c)
        })
    }

    pub(super) fn paint(
        &self,
        painter: &Painter,
        area: Rect,
        axes: &Axes,
        units: Units,
        series: &[Series],
    ) {
        for (period, baseline) in BaselinePeriod::ALL.into_iter().zip(self.0) {
            let Some(baseline) = baseline else { continue };
            for series in series {
                let stats = baseline.temperature(series.kind);
                let y = axes.temperature_y(units.convert_temperature(stats.average_c));
                paint_line(
                    period,
                    painter,
                    &[pos2(area.left(), y), pos2(area.right(), y)],
                    series.color,
                );
            }
        }
    }

    pub(super) fn legend(&self, ui: &mut Ui) {
        let colors = theme::colors(ui);
        for (period, baseline) in BaselinePeriod::ALL.into_iter().zip(self.0) {
            let Some(baseline) = baseline else { continue };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (rect, _) = ui.allocate_exact_size(vec2(22.0, 12.0), Sense::hover());
                paint_line(
                    period,
                    ui.painter(),
                    &[rect.left_center(), rect.right_center()],
                    colors.muted,
                );
                ui.label(theme::text(
                    format!("{} average", period.label()),
                    theme::strong(11.5),
                    colors.muted,
                ))
                .on_hover_text(format!(
                    "Means of the visible temperatures from {} observations for this calendar day.",
                    baseline.instance_count
                ));
            });
        }
    }

    pub(super) fn notices(&self, ui: &mut Ui, options: ChartOptions) {
        for (period, baseline) in BaselinePeriod::ALL.into_iter().zip(self.0) {
            if options.enabled(ChartLayer::Baseline(period)) && baseline.is_none() {
                ui.label(format!(
                    "The {} average is unavailable for this calendar day.",
                    period.label()
                ));
            }
        }
    }
}

pub(super) fn controls(ui: &mut Ui, current: ChartOptions) -> Option<(ChartLayer, bool)> {
    let mut change = None;
    let mut checkbox = |ui: &mut Ui, layer, label: &str, hint: &str| {
        let mut enabled = current.enabled(layer);
        if ui
            .checkbox(&mut enabled, label)
            .on_hover_text(hint)
            .changed()
        {
            change = Some((layer, enabled));
        }
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("Show on chart:");
        for (kind, label) in TemperatureKind::ALL
            .into_iter()
            .zip(["Highs", "Lows", "Midpoints"])
        {
            checkbox(
                ui,
                ChartLayer::Temperature(kind),
                label,
                "Show this temperature and its enabled baseline lines.",
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        checkbox(
            ui,
            ChartLayer::DailyReadings,
            "Daily readings",
            "Turn off to show only the enabled baseline lines.",
        );
        for period in BaselinePeriod::ALL {
            checkbox(
                ui,
                ChartLayer::Baseline(period),
                &format!("{} averages", period.label()),
                "Show averages for the visible temperatures without changing the day card.",
            );
        }
    });
    change
}

#[cfg(test)]
mod tests;
