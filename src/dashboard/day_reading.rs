//! The selected day's readings, their averages, and the archive ranges for highs and lows.

mod range_track;

use self::range_track::RangeScale;
use crate::{
    archive::{DataMode, Instance, TemperatureBaseline, Units, Weather, BASELINE_YEARS},
    layout,
    selection::ArchiveDay,
    theme::{self, FOREST, ON_FOREST, ON_FOREST_MUTED},
};
use eframe::egui::{
    lerp, pos2, vec2, Align, Color32, Frame, Layout, Margin, Painter, Pos2, Rect, Sense, Stroke, Ui,
};
use std::cmp::Ordering;

/// Below this width the panel uses smaller type and padding.
const COMPACT_BELOW_WIDTH: f32 = 425.0;
/// Leave enough space for the endpoint labels before putting the range between the readouts.
const INLINE_RANGE_MIN_WIDTH: f32 = 510.0;
/// Width needed for the baseline note.
const BASELINE_NOTE_MIN_WIDTH: f32 = 124.0;

const WARMER: Color32 = Color32::from_rgb(249, 209, 159);
const COOLER: Color32 = Color32::from_rgb(186, 222, 242);
const BLURB_BACKGROUND: Color32 = Color32::from_rgb(53, 82, 68);
const GOLD: Color32 = Color32::from_rgb(246, 199, 127);

pub(super) fn show(
    ui: &mut Ui,
    selection: &ArchiveDay<'_>,
    instance: Instance,
    units: Units,
    mode: DataMode,
) {
    let compact = ui.available_width() < COMPACT_BELOW_WIDTH;
    let side_padding = if compact { 14 } else { 19 };
    let frame = Frame::new()
        .fill(FOREST)
        .corner_radius(12)
        .inner_margin(Margin::symmetric(side_padding, 13));
    layout::full_width_frame(ui, frame, |ui| {
        ui.spacing_mut().interact_size.y = 17.0;
        ui.spacing_mut().item_spacing.y = 3.0;
        header(ui, selection, compact, mode);
        ui.add_space(8.0);
        temperature_rows(ui, selection, instance.weather, units);
    });
}

fn header(ui: &mut Ui, selection: &ArchiveDay<'_>, compact: bool, mode: DataMode) {
    let (first_year, last_year) = (BASELINE_YEARS.start(), BASELINE_YEARS.end());
    ui.horizontal(|ui| {
        let title = if selection.history.baseline.is_none() {
            "Daily temperatures"
        } else if selection.is_today() {
            "Today vs average"
        } else {
            "This day vs average"
        };
        ui.label(theme::text(
            title,
            theme::display(if compact { 25.0 } else { 30.0 }),
            ON_FOREST,
        ));
        let baseline = selection.history.baseline;
        if let Some(baseline) = baseline.filter(|_| ui.available_width() >= BASELINE_NOTE_MIN_WIDTH)
        {
            let kind = if mode == DataMode::Demo {
                "simulated"
            } else {
                "observed"
            };
            layout::right_to_left(ui, |ui| {
                ui.label(theme::text(
                    format!("{first_year}–{last_year} baseline"),
                    theme::sans(11.0),
                    ON_FOREST_MUTED,
                ))
                .on_hover_text(format!(
                    "Average of {} {kind} instances from {first_year} through {last_year}",
                    baseline.instance_count
                ));
            });
        }
    });
}

fn departure_blurb(ui: &mut Ui, difference: f64, units: Units) {
    let degrees = units.round_temperature_difference(difference);
    let unit = units.degree_unit();
    let (label, color) = match degrees.cmp(&0) {
        Ordering::Greater => (format!("{degrees}{unit} warmer"), WARMER),
        Ordering::Less => (format!("{}{unit} cooler", degrees.abs()), COOLER),
        Ordering::Equal => ("Near average".to_owned(), ON_FOREST_MUTED),
    };
    theme::badge(
        ui,
        theme::text(label, theme::strong(11.5), color),
        BLURB_BACKGROUND,
    );
}

fn temperature_rows(ui: &mut Ui, selection: &ArchiveDay<'_>, selected: Weather, units: Units) {
    let history = selection.history;
    let records = &history.records;
    let baseline = history.baseline;
    let inline = ui.available_width() >= INLINE_RANGE_MIN_WIDTH;
    let highs = TemperatureRange {
        name: "high",
        minimum: records.lowest_high,
        maximum: records.highest_high,
        celsius: |weather| weather.high_c,
    };
    let lows = TemperatureRange {
        name: "low",
        minimum: records.lowest_low,
        maximum: records.highest_low,
        celsius: |weather| weather.low_c,
    };
    highs.row(
        ui,
        units,
        selected,
        baseline.map(|baseline| baseline.high),
        inline,
    );
    let separator_space = if inline { 10.0 } else { 6.0 };
    ui.add_space(separator_space);
    theme::rule(ui);
    ui.add_space(separator_space);
    lows.row(
        ui,
        units,
        selected,
        baseline.map(|baseline| baseline.low),
        inline,
    );
}

/// A high or low temperature range and the instances that set its endpoints.
struct TemperatureRange {
    name: &'static str,
    minimum: Instance,
    maximum: Instance,
    celsius: fn(Weather) -> f64,
}

impl TemperatureRange {
    /// Keep the full width of the range on narrow windows so its labels still fit.
    fn row(
        &self,
        ui: &mut Ui,
        units: Units,
        selected: Weather,
        baseline: Option<TemperatureBaseline>,
        inline: bool,
    ) {
        let current = (self.celsius)(selected);
        let reading = |ui: &mut Ui| {
            ui.label(theme::kicker(self.name.to_uppercase(), ON_FOREST_MUTED));
            ui.label(theme::text(
                units.format_temperature(current),
                theme::display(if inline { 31.0 } else { 24.0 }),
                ON_FOREST,
            ));
        };
        let departure = |ui: &mut Ui| {
            if let Some(baseline) = baseline {
                departure_blurb(ui, current - baseline.average_c, units);
            }
        };

        if inline {
            const COLUMN_GAP: f32 = 14.0;
            let content = ui.available_width() - 2.0 * COLUMN_GAP;
            let reading_width = 82.0 / content;
            let departure_width = 98.0 / content;
            let track_width = 1.0 - reading_width - departure_width;
            layout::columns(
                ui,
                &[reading_width, track_width, departure_width],
                COLUMN_GAP,
                |columns| {
                    reading(&mut columns[0]);
                    columns[1].add_space(10.0);
                    self.track(&mut columns[1], units, current, baseline);
                    columns[2].add_space(7.0);
                    columns[2].with_layout(Layout::top_down(Align::Max), departure);
                },
            );
        } else {
            ui.horizontal(|ui| {
                reading(ui);
                layout::right_to_left(ui, departure);
            });
            self.track(ui, units, current, baseline);
        }
    }

    fn track(
        &self,
        ui: &mut Ui,
        units: Units,
        selected: f64,
        baseline: Option<TemperatureBaseline>,
    ) {
        let celsius = self.celsius;
        let lowest = celsius(self.minimum.weather);
        let highest = celsius(self.maximum.weather);
        let scale = RangeScale::new(lowest, highest);
        let deviations = deviation_values(baseline, lowest, highest);
        deviation_labels(ui, &scale, units, deviations);

        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
        let (left, right, y) = (rect.left() + 5.0, rect.right() - 5.0, rect.center().y);
        let position = |value| pos2(lerp(left..=right, scale.fraction_at(value)), y);
        let painter = ui.painter();
        scale.paint_track(
            painter,
            Rect::from_min_max(pos2(left, y - 2.5), pos2(right, y + 2.5)),
            baseline,
        );
        for value in deviations.into_iter().flatten() {
            dashed_notch(
                painter,
                position(value),
                7.0,
                Stroke::new(1.5, ON_FOREST_MUTED),
            );
        }
        if let Some(baseline) = baseline {
            let tick = position(baseline.average_c);
            painter.line_segment(
                [tick - vec2(0.0, 6.0), tick + vec2(0.0, 6.0)],
                Stroke::new(2.0, ON_FOREST_MUTED),
            );
        }
        ui.painter()
            .circle(position(selected), 5.7, GOLD, Stroke::new(1.0, FOREST));

        let label = |value, year| format!("{} ({year})", units.format_temperature(value));
        let average_label = baseline.map(|baseline| {
            let average = baseline.average_c;
            (
                position(average).x,
                format!("Avg. {}", units.format_temperature(average)),
            )
        });
        range_labels(
            ui,
            [
                label(lowest, self.minimum.year()),
                label(highest, self.maximum.year()),
            ],
            average_label,
        );
    }
}

/// Don't move a notch (or its label) onto a record it falls outside of.
fn deviation_values(
    baseline: Option<TemperatureBaseline>,
    lowest: f64,
    highest: f64,
) -> [Option<f64>; 2] {
    let Some(baseline) = baseline.filter(|baseline| baseline.std_dev_c > f64::EPSILON) else {
        return [None, None];
    };
    [-1.0, 1.0].map(|sign| {
        let value = baseline.average_c + sign * baseline.std_dev_c;
        (lowest..=highest).contains(&value).then_some(value)
    })
}

/// Center each deviation label over its notch, shifting it only to keep it in bounds or legible.
fn deviation_labels(ui: &mut Ui, scale: &RangeScale, units: Units, values: [Option<f64>; 2]) {
    const ROW_HEIGHT: f32 = 14.0;
    const GAP: f32 = 6.0;

    let bounds = ui.available_rect_before_wrap();
    let mut labels: Vec<_> = values
        .into_iter()
        .zip(["−1 SD", "+1 SD"])
        .filter_map(|(value, sign)| {
            let value = value?;
            let text = format!("{sign}: {}", units.format_temperature(value));
            let galley = ui
                .painter()
                .layout_no_wrap(text, theme::sans(10.5), ON_FOREST_MUTED);
            let center = lerp(
                (bounds.left() + 5.0)..=(bounds.right() - 5.0),
                scale.fraction_at(value),
            );
            let x = label_left(bounds, center, galley.size().x);
            Some((x, galley))
        })
        .collect();
    if labels.is_empty() {
        return;
    }

    let mut separate_rows = false;
    if let [(left, left_text), (right, right_text)] = labels.as_mut_slice() {
        let left_width = left_text.size().x;
        let right_width = right_text.size().x;
        if *left + left_width + GAP > *right {
            let combined_width = left_width + GAP + right_width;
            if combined_width <= bounds.width() {
                let center = (*left + *right + right_width) / 2.0;
                *left = label_left(bounds, center, combined_width);
                *right = *left + left_width + GAP;
            } else {
                separate_rows = true;
            }
        }
    }

    let height = if separate_rows {
        2.0 * ROW_HEIGHT
    } else {
        ROW_HEIGHT
    };
    let (rect, _) = ui.allocate_exact_size(vec2(bounds.width(), height), Sense::hover());
    for (index, (x, text)) in labels.into_iter().enumerate() {
        let row = if separate_rows { index as f32 } else { 0.0 };
        let y = rect.top() + row * ROW_HEIGHT + (ROW_HEIGHT - text.size().y) / 2.0;
        ui.painter().galley(pos2(x, y), text, ON_FOREST_MUTED);
    }
}

fn label_left(bounds: Rect, center: f32, width: f32) -> f32 {
    (center - width / 2.0).clamp(bounds.left(), (bounds.right() - width).max(bounds.left()))
}

/// Keep the average under its notch. Give the endpoints their own row if the labels would overlap.
fn range_labels(ui: &mut Ui, endpoints: [String; 2], average: Option<(f32, String)>) {
    const ROW_HEIGHT: f32 = 15.0;
    const LABEL_GAP: f32 = 6.0;

    let galley = |text| {
        ui.painter()
            .layout_no_wrap(text, theme::sans(10.5), ON_FOREST_MUTED)
    };
    let [minimum, maximum] = endpoints.map(galley);
    let available = ui.available_rect_before_wrap();
    let average = average.map(|(notch_x, text)| {
        let text = galley(text);
        let width = text.size().x;
        let x = label_left(available, notch_x, width);
        let overlaps = x < available.left() + minimum.size().x + LABEL_GAP
            || x + width > available.right() - maximum.size().x - LABEL_GAP;
        (x, text, overlaps)
    });
    let height = if average.as_ref().is_some_and(|(_, _, overlaps)| *overlaps) {
        2.0 * ROW_HEIGHT
    } else {
        ROW_HEIGHT
    };
    let (rect, _) = ui.allocate_exact_size(vec2(available.width(), height), Sense::hover());
    let endpoint_y = rect.bottom() - ROW_HEIGHT / 2.0;
    for (x, text) in [
        (rect.left(), minimum),
        (rect.right() - maximum.size().x, maximum),
    ] {
        ui.painter().galley(
            pos2(x, endpoint_y - text.size().y / 2.0),
            text,
            ON_FOREST_MUTED,
        );
    }
    if let Some((x, text, _)) = average {
        let y = rect.top() + (ROW_HEIGHT - text.size().y) / 2.0;
        ui.painter().galley(pos2(x, y), text, ON_FOREST_MUTED);
    }
}

fn dashed_notch(painter: &Painter, center: Pos2, half_height: f32, stroke: Stroke) {
    for direction in [-1.0, 1.0] {
        let end = direction * half_height;
        painter.line_segment(
            [center + vec2(0.0, end * 0.5), center + vec2(0.0, end)],
            stroke,
        );
    }
}
