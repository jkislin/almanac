//! The selected day's readings, their averages, and the archive ranges for highs and lows.

mod range_track;

use self::range_track::RangeScale;
use crate::{
    archive::{
        DailySource, DataMode, Instance, TemperatureBaseline, Units, Weather, BASELINE_YEARS,
    },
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

#[derive(Clone, Copy)]
pub(super) struct Reading {
    pub(super) high_c: Option<f64>,
    pub(super) low_c: Option<f64>,
    pub(super) source: DailySource,
    pub(super) precip_mm: Option<f64>,
}

pub(super) struct View<'a> {
    pub(super) day: Option<&'a ArchiveDay<'a>>,
    pub(super) units: Units,
    pub(super) mode: DataMode,
    pub(super) is_today: bool,
    pub(super) history_loading: bool,
}

impl Reading {
    pub(super) fn observed(weather: Weather, source: DailySource) -> Self {
        Self {
            high_c: Some(weather.high_c),
            low_c: Some(weather.low_c),
            source,
            precip_mm: weather.precip_mm,
        }
    }

    pub(super) fn missing() -> Self {
        Self {
            high_c: None,
            low_c: None,
            source: DailySource::Automatic,
            precip_mm: None,
        }
    }

    pub(super) fn low_label(&self) -> &'static str {
        match self.source {
            DailySource::Forecast => "Overnight low",
            DailySource::ArchivedForecast => "Morning low",
            _ => "Low",
        }
    }

    pub(super) fn marked(&self) -> bool {
        matches!(
            self.source,
            DailySource::Acis | DailySource::Forecast | DailySource::ArchivedForecast
        )
    }

    pub(super) fn day_type(&self) -> &'static str {
        match self.source {
            DailySource::Automatic => "Simulated",
            DailySource::Noaa => "NOAA/NCEI observation",
            DailySource::Acis => "Preliminary RCC ACIS observation",
            DailySource::Forecast => "NWS forecast",
            DailySource::ArchivedForecast => "Archived forecast (GFS MOS)",
        }
    }

    pub(super) fn is_forecast(&self) -> bool {
        matches!(
            self.source,
            DailySource::Forecast | DailySource::ArchivedForecast
        )
    }
}

pub(super) fn show(
    ui: &mut Ui,
    view: View<'_>,
    reading: Reading,
    footer: impl FnOnce(&mut Ui),
) -> Rect {
    let View {
        day,
        units,
        mode,
        is_today,
        history_loading,
    } = view;
    let compact = ui.available_width() < COMPACT_BELOW_WIDTH;
    let side_padding = if compact { 14 } else { 19 };
    let frame = Frame::new()
        .fill(FOREST)
        .corner_radius(12)
        .inner_margin(Margin::symmetric(side_padding, 13));
    let response = layout::full_width_frame(ui, frame, |ui| {
        ui.spacing_mut().interact_size.y = 17.0;
        ui.spacing_mut().item_spacing.y = 3.0;
        header(ui, day, compact, mode, is_today);
        ui.add_space(8.0);
        temperature_rows(ui, day, &reading, units, history_loading);
        footer(ui);
    })
    .response;
    response.rect
}

fn header(
    ui: &mut Ui,
    day: Option<&ArchiveDay<'_>>,
    compact: bool,
    mode: DataMode,
    is_today: bool,
) {
    let (first_year, last_year) = (BASELINE_YEARS.start(), BASELINE_YEARS.end());
    ui.horizontal_wrapped(|ui| {
        let title = if is_today {
            "Today vs average"
        } else {
            "This day vs average"
        };
        ui.label(theme::text(
            title,
            theme::display(if compact { 25.0 } else { 30.0 }),
            ON_FOREST,
        ));
        let baseline = day.and_then(|day| day.history.baseline);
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
        } else if baseline.is_none() && ui.available_width() >= BASELINE_NOTE_MIN_WIDTH {
            layout::right_to_left(ui, |ui| {
                ui.label(theme::text(
                    "Baseline unavailable",
                    theme::sans(11.0),
                    ON_FOREST_MUTED,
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

fn reading_value(
    ui: &mut Ui,
    label: &str,
    value: Option<f64>,
    units: Units,
    marked: bool,
    large: bool,
) {
    ui.label(theme::kicker(label.to_uppercase(), ON_FOREST_MUTED));
    let text = value.map_or_else(
        || "—".to_owned(),
        |value| {
            let suffix = if marked { "*" } else { "" };
            format!("{}{suffix}", units.format_temperature(value))
        },
    );
    ui.label(theme::text(
        text,
        theme::display(if large { 31.0 } else { 24.0 }),
        ON_FOREST,
    ));
}

fn temperature_rows(
    ui: &mut Ui,
    selection: Option<&ArchiveDay<'_>>,
    reading: &Reading,
    units: Units,
    history_loading: bool,
) {
    let history = selection.map(|selection| selection.history);
    let baseline = history.and_then(|history| history.baseline);
    let inline = ui.available_width() >= INLINE_RANGE_MIN_WIDTH;
    let highs = TemperatureRange {
        name: "High",
        endpoints: history
            .map(|history| (history.records.lowest_high, history.records.highest_high)),
        celsius: |weather| weather.high_c,
        history_loading,
    };
    let lows = TemperatureRange {
        name: reading.low_label(),
        endpoints: history.map(|history| (history.records.lowest_low, history.records.highest_low)),
        celsius: |weather| weather.low_c,
        history_loading,
    };
    highs.row(
        ui,
        units,
        reading.high_c,
        baseline.map(|baseline| baseline.high),
        inline,
        reading.marked(),
    );
    let separator_space = if inline { 10.0 } else { 6.0 };
    ui.add_space(separator_space);
    theme::rule(ui);
    ui.add_space(separator_space);
    lows.row(
        ui,
        units,
        reading.low_c,
        baseline.map(|baseline| baseline.low),
        inline,
        reading.marked(),
    );
}

/// A high or low temperature range and the instances that set its endpoints.
struct TemperatureRange {
    name: &'static str,
    endpoints: Option<(Instance, Instance)>,
    celsius: fn(Weather) -> f64,
    history_loading: bool,
}

impl TemperatureRange {
    /// Keep the full width of the range on narrow windows so its labels still fit.
    fn row(
        &self,
        ui: &mut Ui,
        units: Units,
        current: Option<f64>,
        baseline: Option<TemperatureBaseline>,
        inline: bool,
        marked: bool,
    ) {
        let reading = |ui: &mut Ui| reading_value(ui, self.name, current, units, marked, inline);
        let departure = |ui: &mut Ui| {
            if let (Some(baseline), Some(current)) = (baseline, current) {
                departure_blurb(ui, current - baseline.average_c, units);
            }
        };

        if inline {
            const COLUMN_GAP: f32 = 14.0;
            let content = ui.available_width() - 2.0 * COLUMN_GAP;
            let reading_width = (if marked { 110.0 } else { 82.0 }) / content;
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
        selected: Option<f64>,
        baseline: Option<TemperatureBaseline>,
    ) {
        let celsius = self.celsius;
        let Some((minimum, maximum)) = self.endpoints else {
            // Reserve the track independently of the forecast. This isn't a temperature scale
            // until the historical endpoints are known.
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
            let y = rect.center().y;
            let stroke = Stroke::new(1.0_f32, ON_FOREST_MUTED.gamma_multiply(0.35));
            ui.painter().line_segment(
                [pos2(rect.left() + 5.0, y), pos2(rect.right() - 5.0, y)],
                stroke,
            );
            let label = if self.history_loading {
                "Loading observed range…"
            } else {
                "No observed range"
            };
            ui.label(theme::text(label, theme::sans(10.5), ON_FOREST_MUTED));
            return;
        };
        let lowest = celsius(minimum.weather);
        let highest = celsius(maximum.weather);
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
                Stroke::new(1.5_f32, ON_FOREST_MUTED),
            );
        }
        if let Some(baseline) = baseline {
            let tick = position(baseline.average_c);
            painter.line_segment(
                [tick - vec2(0.0, 6.0), tick + vec2(0.0, 6.0)],
                Stroke::new(2.0_f32, ON_FOREST_MUTED),
            );
        }
        if let Some(selected) = selected {
            // A forecast can sit outside the historical record. Keep the record endpoints fixed.
            let in_range = (lowest..=highest).contains(&selected);
            let (fill, outline) = if in_range {
                (GOLD, FOREST)
            } else {
                (FOREST, GOLD)
            };
            ui.painter()
                .circle(position(selected), 5.7, fill, Stroke::new(1.0_f32, outline));
            if !in_range {
                let info = if selected < lowest {
                    "Below archived range"
                } else {
                    "Above archived range"
                };
                let marker = Rect::from_center_size(position(selected), vec2(14.0, 14.0));
                ui.interact(
                    marker,
                    ui.next_auto_id().with("outside-range"),
                    Sense::hover(),
                )
                .on_hover_text(info);
            }
        }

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
                label(lowest, minimum.year()),
                label(highest, maximum.year()),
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
