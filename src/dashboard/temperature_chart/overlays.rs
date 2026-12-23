//! Optional high and low reference lines from two same-calendar-day baselines.

use super::{Axes, Series};
use crate::dashboard::HistoryView;
use crate::{
    archive::{Baseline, BaselinePeriod, Units},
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

#[derive(Clone, Copy, Default)]
pub(crate) struct Overlays([bool; 2]);

impl Overlays {
    pub(crate) fn set(&mut self, period: BaselinePeriod, enabled: bool) {
        self.0[period as usize] = enabled;
    }

    fn enabled(self, period: BaselinePeriod) -> bool {
        self.0[period as usize]
    }
}

pub(super) struct ReferenceLines([Option<Baseline>; 2]);

impl ReferenceLines {
    pub(super) fn new(history: HistoryView<'_>, overlays: Overlays) -> Self {
        Self(BaselinePeriod::ALL.map(|period| {
            if overlays.enabled(period) {
                history.baseline(period)
            } else {
                None
            }
        }))
    }

    pub(super) fn paint(
        &self,
        painter: &Painter,
        area: Rect,
        axes: &Axes,
        units: Units,
        series: [&Series; 2],
    ) {
        for (period, baseline) in BaselinePeriod::ALL.into_iter().zip(self.0) {
            let Some(baseline) = baseline else { continue };
            for (stats, series) in [baseline.high, baseline.low].into_iter().zip(series) {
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
                    "Mean high and low from {} instances for this calendar day.",
                    baseline.instance_count
                ));
            });
        }
    }

    pub(super) fn notices(&self, ui: &mut Ui, overlays: Overlays) {
        for (period, baseline) in BaselinePeriod::ALL.into_iter().zip(self.0) {
            if overlays.enabled(period) && baseline.is_none() {
                ui.label(format!(
                    "The {} average is unavailable for this calendar day.",
                    period.label()
                ));
            }
        }
    }
}

pub(super) fn controls(ui: &mut Ui, current: Overlays) -> Option<(BaselinePeriod, bool)> {
    ui.horizontal_wrapped(|ui| {
        let mut change = None;
        for period in BaselinePeriod::ALL {
            let mut enabled = current.enabled(period);
            if ui
                .checkbox(&mut enabled, format!("{} averages", period.label()))
                .on_hover_text(
                    "Show the mean high and low on the chart without changing the comparison baseline.",
                )
                .changed()
            {
                change = Some((period, enabled));
            }
        }
        change
    })
    .inner
}

#[cfg(test)]
mod tests;
