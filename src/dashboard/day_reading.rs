//! The selected day's readings, their averages, and the archive ranges for highs and lows.

mod range_track;

use self::range_track::RangeScale;
use crate::{
    archive::{Instance, TemperatureBaseline, Units, Weather, BASELINE_YEARS},
    layout,
    selection::Selection,
    theme::{self, FOREST, ON_FOREST, ON_FOREST_MUTED},
};
use eframe::egui::{
    lerp, pos2, vec2, Align, Color32, Frame, Layout, Margin, Painter, Pos2, Rect, Response, Sense,
    Stroke, Ui,
};
use std::cmp::Ordering;

/// Below this width the panel uses smaller type and padding.
const COMPACT_BELOW_WIDTH: f32 = 425.0;
/// Leave enough space for the endpoint labels before putting the range between the readouts.
const INLINE_RANGE_MIN_WIDTH: f32 = 510.0;
/// Widths needed for the baseline note and the key of the range bar.
const BASELINE_NOTE_MIN_WIDTH: f32 = 124.0;
const RANGE_KEY_MIN_WIDTH: f32 = 150.0;

const WARMER: Color32 = Color32::from_rgb(249, 209, 159);
const COOLER: Color32 = Color32::from_rgb(186, 222, 242);
const BLURB_BACKGROUND: Color32 = Color32::from_rgb(53, 82, 68);
const GOLD: Color32 = Color32::from_rgb(246, 199, 127);

pub(super) fn show(ui: &mut Ui, selection: &Selection, units: Units) {
    let compact = ui.available_width() < COMPACT_BELOW_WIDTH;
    let side_padding = if compact { 14 } else { 19 };
    let frame = Frame::new()
        .fill(FOREST)
        .corner_radius(12)
        .inner_margin(Margin::symmetric(side_padding, 13));
    layout::full_width_frame(ui, frame, |ui| {
        ui.spacing_mut().interact_size.y = 17.0;
        ui.spacing_mut().item_spacing.y = 3.0;
        header(ui, selection, compact);
        ui.add_space(8.0);
        temperature_rows(ui, selection, units);
    });
}

fn header(ui: &mut Ui, selection: &Selection, compact: bool) {
    let (first_year, last_year) = (BASELINE_YEARS.start(), BASELINE_YEARS.end());
    ui.horizontal(|ui| {
        ui.label(theme::text(
            if selection.is_today() {
                "Today vs average"
            } else {
                "This day vs average"
            },
            theme::display(if compact { 25.0 } else { 30.0 }),
            ON_FOREST,
        ));
        let baseline = selection.history().baseline;
        if let Some(baseline) = baseline.filter(|_| ui.available_width() >= BASELINE_NOTE_MIN_WIDTH)
        {
            layout::right_to_left(ui, |ui| {
                ui.label(theme::text(
                    format!("{first_year}–{last_year} baseline"),
                    theme::sans(11.0),
                    ON_FOREST_MUTED,
                ))
                .on_hover_text(format!(
                    "Average of {} simulated instances from {first_year} through {last_year}",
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

fn temperature_rows(ui: &mut Ui, selection: &Selection, units: Units) {
    let history = selection.history();
    let records = &history.records;
    let selected = selection.instance().weather;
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
    if ui.available_width() >= RANGE_KEY_MIN_WIDTH {
        ui.add_space(8.0);
        ui.horizontal(|ui| range_key(ui, baseline.is_some()));
    }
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
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
        let (left, right, y) = (rect.left() + 5.0, rect.right() - 5.0, rect.center().y);
        let scale = RangeScale::new(lowest, highest);
        let position = |value| pos2(lerp(left..=right, scale.fraction_at(value)), y);
        let painter = ui.painter();
        scale.paint_track(
            painter,
            Rect::from_min_max(pos2(left, y - 2.5), pos2(right, y + 2.5)),
            baseline,
        );
        if let Some(baseline) = baseline {
            let average = baseline.average_c;
            let spread = baseline.std_dev_c;
            if spread > f64::EPSILON {
                for value in [average - spread, average + spread] {
                    // Don't move an out-of-range notch onto the record endpoint.
                    if (lowest..=highest).contains(&value) {
                        dashed_notch(
                            painter,
                            position(value),
                            7.0,
                            Stroke::new(1.5, ON_FOREST_MUTED),
                        );
                    }
                }
            }
            let tick = position(average);
            painter.line_segment(
                [tick - vec2(0.0, 6.0), tick + vec2(0.0, 6.0)],
                Stroke::new(2.0, ON_FOREST_MUTED),
            );
        }
        ui.painter()
            .circle(position(selected), 5.7, GOLD, Stroke::new(1.0, FOREST));

        let label = |value, rank, year| {
            format!(
                "{} {rank} {} ({year})",
                units.format_temperature(value),
                self.name
            )
        };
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
                label(lowest, "lowest", self.minimum.year()),
                label(highest, "highest", self.maximum.year()),
            ],
            average_label,
        );
    }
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
        let left = available.left();
        let x = (notch_x - width / 2.0).clamp(left, (available.right() - width).max(left));
        let overlaps = x < left + minimum.size().x + LABEL_GAP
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

/// One key for both ranges.
fn range_key(ui: &mut Ui, has_baseline: bool) {
    layout::right_to_left(ui, |ui| {
        key_item(ui, "Selected", GOLD, Mark::Dot);
        if has_baseline {
            key_item(ui, "Avg.", ON_FOREST_MUTED, Mark::Tick);
            key_item(ui, "±1 SD", ON_FOREST_MUTED, Mark::DashedTick).on_hover_text(format!(
                "Green spans one standard deviation on either side of the {}–{} average. \
                 Notches outside the archive range are omitted.",
                BASELINE_YEARS.start(),
                BASELINE_YEARS.end(),
            ));
        }
    });
}

/// The shape used for a marker on the range bar.
enum Mark {
    Dot,
    Tick,
    DashedTick,
}

/// One entry of the range bar's key: a word followed by the marker it stands for.
fn key_item(ui: &mut Ui, label: &str, color: Color32, mark: Mark) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(theme::text(label, theme::sans(10.0), color));
        let (rect, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
        let center = rect.center();
        match mark {
            Mark::Dot => {
                ui.painter().circle_filled(center, 2.7, color);
            }
            Mark::Tick => {
                ui.painter().line_segment(
                    [center - vec2(0.0, 3.5), center + vec2(0.0, 3.5)],
                    Stroke::new(1.3, color),
                );
            }
            Mark::DashedTick => {
                dashed_notch(ui.painter(), center, 4.0, Stroke::new(1.3, color));
            }
        }
    })
    .response
}
