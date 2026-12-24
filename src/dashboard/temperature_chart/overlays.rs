//! History chart controls and optional baseline lines for the selected calendar period.

use super::{Axes, Series};
use crate::{
    archive::{Baseline, BaselinePeriod, Resolution, TemperatureKind, Units},
    dashboard::{HistoryView, older_archive_note},
    theme,
    weather_data::OlderStatus,
};
use eframe::egui::{Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

fn paint_line(period: BaselinePeriod, painter: &Painter, line: &[Pos2], color: Color32) {
    let (length, gap) = match period {
        BaselinePeriod::Modern => (9.0, 4.0),
        BaselinePeriod::WmoReference => (16.0, 5.0),
        BaselinePeriod::Early => (6.0, 6.0),
        BaselinePeriod::Custom => (4.0, 2.0),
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
    PeriodReadings,
    Baseline(BaselinePeriod),
}

#[derive(Clone, Copy)]
pub(crate) struct ChartOptions {
    temperatures: [bool; TemperatureKind::ALL.len()],
    period_readings: bool,
    baselines: [bool; BaselinePeriod::ALL.len()],
}

impl Default for ChartOptions {
    fn default() -> Self {
        Self {
            temperatures: TemperatureKind::ALL.map(|kind| kind == TemperatureKind::Midpoint),
            period_readings: true,
            baselines: BaselinePeriod::ALL.map(|period| period == BaselinePeriod::Modern),
        }
    }
}

impl ChartOptions {
    pub(crate) fn set(&mut self, layer: ChartLayer, enabled: bool) {
        match layer {
            ChartLayer::Temperature(kind) => self.temperatures[kind.index()] = enabled,
            ChartLayer::PeriodReadings => self.period_readings = enabled,
            ChartLayer::Baseline(period) => self.baselines[period.index()] = enabled,
        }
    }

    pub(super) fn enabled(self, layer: ChartLayer) -> bool {
        match layer {
            ChartLayer::Temperature(kind) => self.temperatures[kind.index()],
            ChartLayer::PeriodReadings => self.period_readings,
            ChartLayer::Baseline(period) => self.baselines[period.index()],
        }
    }
}

pub(super) struct ReferenceLines([Option<Baseline>; BaselinePeriod::ALL.len()]);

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

    pub(super) fn legend(&self, ui: &mut Ui, resolution: Resolution) {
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
                    "Means of the visible temperatures from {} observed {}s in the baseline period.",
                    baseline.instance_count,
                    resolution.period_name()
                ));
            });
        }
    }

    pub(super) fn notices(
        &self,
        ui: &mut Ui,
        options: ChartOptions,
        resolution: Resolution,
        older_status: OlderStatus,
    ) {
        let enabled = BaselinePeriod::ALL
            .into_iter()
            .filter(|&period| options.enabled(ChartLayer::Baseline(period)));
        if enabled.clone().any(BaselinePeriod::needs_older_archive) {
            if let Some(note) = older_archive_note(older_status) {
                ui.label(note).on_hover_text(
                    "Turn this overlay off and on to request this city's older records.",
                );
            }
        }
        for period in enabled {
            if self.0[period.index()].is_none()
                && (!period.needs_older_archive() || older_status.checked())
            {
                ui.label(format!(
                    "The {} average is unavailable for this {}.",
                    period.label(),
                    resolution.period_name()
                ));
            }
        }
    }
}

pub(super) fn controls(
    ui: &mut Ui,
    current: ChartOptions,
    resolution: Resolution,
) -> Option<(ChartLayer, bool)> {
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
            .zip(["Highs", "Midpoints", "Lows"])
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
            ChartLayer::PeriodReadings,
            &format!("{} readings", resolution.adjective()),
            "Turn off to show only the enabled baseline lines.",
        );
        for period in BaselinePeriod::ALL {
            checkbox(
                ui,
                ChartLayer::Baseline(period),
                &format!("{} averages", period.label()),
                period.description(),
            );
        }
    });
    change
}

#[cfg(test)]
mod tests;
