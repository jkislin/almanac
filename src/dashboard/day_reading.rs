//! The selected day's readings, their averages, and the archive ranges for highs and lows.

use crate::{
    archive::{Instance, TemperatureBaseline, Units, Weather, BASELINE_YEARS},
    layout,
    selection::Selection,
    theme::{self, FOREST, ON_FOREST, ON_FOREST_MUTED},
};
use eframe::egui::{
    lerp, pos2, vec2, Color32, Frame, Margin, Mesh, Painter, Pos2, Rect, Response, Sense, Shape,
    Stroke, Ui,
};
use std::cmp::Ordering;

/// Below this width the panel uses smaller type and padding.
const COMPACT_BELOW_WIDTH: f32 = 425.0;
/// From this width the high and low blurbs sit beside the title; narrower, they wrap below it.
const BLURBS_BESIDE_TITLE_MIN_WIDTH: f32 = 620.0;
/// Widths needed for the baseline note and the key of the range bar.
const BASELINE_NOTE_MIN_WIDTH: f32 = 168.0;
const RANGE_KEY_MIN_WIDTH: f32 = 150.0;

const WARMER: Color32 = Color32::from_rgb(249, 209, 159);
const COOLER: Color32 = Color32::from_rgb(186, 222, 242);
const BLURB_BACKGROUND: Color32 = Color32::from_rgb(53, 82, 68);
const GOLD: Color32 = Color32::from_rgb(246, 199, 127);
const LIGHT_RED: Color32 = Color32::from_rgb(251, 178, 171);
const DEEP_RED: Color32 = Color32::from_rgb(213, 88, 81);
const DEEP_BLUE: Color32 = Color32::from_rgb(63, 132, 215);
const LIGHT_BLUE: Color32 = Color32::from_rgb(164, 210, 249);

/// On a split dashboard, `row_height` is the height of the neighboring map and note.
pub(super) fn show(ui: &mut Ui, selection: &Selection, units: Units, row_height: Option<f32>) {
    let width = ui.available_width();
    let compact = width < COMPACT_BELOW_WIDTH;
    let stretched = row_height.is_some();
    let side_padding = if compact { 14 } else { 19 };
    let vertical_padding = if stretched { 16 } else { 10 };
    // Leave room for the departure badges when they wrap below the title.
    let vertical_spacing = match (stretched, width >= BLURBS_BESIDE_TITLE_MIN_WIDTH) {
        (true, true) => 12.0,
        (true, false) => 9.0,
        (false, _) => 3.0,
    };
    let frame = Frame::new()
        .fill(FOREST)
        .corner_radius(12)
        .inner_margin(Margin::symmetric(side_padding, vertical_padding));
    layout::full_width_frame(ui, frame, |ui| {
        if let Some(height) = row_height {
            ui.set_min_height((height - frame.total_margin().sum().y).max(0.0));
        }
        ui.spacing_mut().interact_size.y = 17.0;
        ui.spacing_mut().item_spacing.y = vertical_spacing;
        header(ui, selection);
        title(ui, selection, width, compact, units);
        ui.add_space(3.0);
        readings(ui, selection.instance().weather, units, compact);
        ui.add_space(4.0);
        temperature_ranges(ui, selection, units);
    });
}

fn header(ui: &mut Ui, selection: &Selection) {
    let (first_year, last_year) = (BASELINE_YEARS.start(), BASELINE_YEARS.end());
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::kicker(
            format!("SELECTED INSTANCE  /  {}", selection.date().format("%Y")),
            ON_FOREST_MUTED,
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

/// "Today vs average" (or "This day vs average") with how far the high and low are from average.
fn title(ui: &mut Ui, selection: &Selection, width: f32, compact: bool, units: Units) {
    let weather = selection.instance().weather;
    let average = selection.history().average();
    let blurbs_beside_title = width >= BLURBS_BESIDE_TITLE_MIN_WIDTH;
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
        if let Some(average) = average.filter(|_| blurbs_beside_title) {
            departure_blurbs(ui, weather, average, units);
        }
    });
    if let Some(average) = average.filter(|_| !blurbs_beside_title) {
        ui.horizontal_wrapped(|ui| departure_blurbs(ui, weather, average, units));
    }
}

/// "High 4°F warmer" and "Low 2°F cooler" tags.
fn departure_blurbs(ui: &mut Ui, weather: Weather, average: Weather, units: Units) {
    for (name, difference) in [
        ("High", weather.high_c - average.high_c),
        ("Low", weather.low_c - average.low_c),
    ] {
        let degrees = units.round_temperature_difference(difference);
        let unit = units.degree_unit();
        let (label, color) = match degrees.cmp(&0) {
            Ordering::Greater => (format!("{name} {degrees}{unit} warmer"), WARMER),
            Ordering::Less => (format!("{name} {}{unit} cooler", degrees.abs()), COOLER),
            Ordering::Equal => (format!("{name} near average"), ON_FOREST_MUTED),
        };
        theme::badge(
            ui,
            theme::text(label, theme::strong(11.5), color),
            BLURB_BACKGROUND,
        );
    }
}

/// The instance's high and low temperatures. The averages are labeled on the range bars.
fn readings(ui: &mut Ui, weather: Weather, units: Units, compact: bool) {
    let columns = [("DAILY HIGH", weather.high_c), ("DAILY LOW", weather.low_c)];
    layout::columns(ui, &[0.5; 2], 8.0, |cells| {
        for (cell, (label, value)) in cells.iter_mut().zip(columns) {
            cell.label(theme::text(
                label,
                theme::strong(if compact { 9.0 } else { 10.5 }),
                ON_FOREST_MUTED,
            ));
            cell.label(theme::text(
                units.format_temperature(value),
                theme::display(if compact { 26.0 } else { 36.0 }),
                ON_FOREST,
            ));
        }
    });
}

fn temperature_ranges(ui: &mut Ui, selection: &Selection, units: Units) {
    let history = selection.history();
    let records = &history.records;
    let selected = selection.instance().weather;
    let baseline = history.baseline;
    let highs = TemperatureRange {
        heading: "HIGHS ACROSS THE ARCHIVE",
        name: "high",
        minimum: records.lowest_high,
        maximum: records.highest_high,
        celsius: |weather| weather.high_c,
        track_colors: [LIGHT_RED, DEEP_RED],
    };
    let lows = TemperatureRange {
        heading: "LOWS ACROSS THE ARCHIVE",
        name: "low",
        minimum: records.lowest_low,
        maximum: records.highest_low,
        celsius: |weather| weather.low_c,
        track_colors: [DEEP_BLUE, LIGHT_BLUE],
    };
    highs.show(
        ui,
        units,
        selected,
        baseline.map(|baseline| baseline.high),
        true,
    );
    ui.add_space(6.0);
    lows.show(
        ui,
        units,
        selected,
        baseline.map(|baseline| baseline.low),
        false,
    );
}

/// A high or low temperature range and the instances that set its endpoints.
struct TemperatureRange {
    heading: &'static str,
    name: &'static str,
    minimum: Instance,
    maximum: Instance,
    celsius: fn(Weather) -> f64,
    /// Colors at the lower and upper ends of the temperature scale, respectively.
    track_colors: [Color32; 2],
}

impl TemperatureRange {
    fn show(
        &self,
        ui: &mut Ui,
        units: Units,
        selected: Weather,
        baseline: Option<TemperatureBaseline>,
        show_key: bool,
    ) {
        let celsius = self.celsius;
        let lowest = celsius(self.minimum.weather);
        let highest = celsius(self.maximum.weather);
        let selected = celsius(selected);

        ui.horizontal(|ui| {
            ui.label(theme::kicker(self.heading, ON_FOREST_MUTED));
            if show_key && ui.available_width() >= RANGE_KEY_MIN_WIDTH {
                range_key(ui, baseline.is_some());
            }
        });

        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
        let (left, right, y) = (rect.left() + 5.0, rect.right() - 5.0, rect.center().y);
        let span = highest - lowest;
        let position = |value: f64| {
            let fraction = if span > f64::EPSILON {
                ((value - lowest) / span).clamp(0.0, 1.0)
            } else {
                0.5
            };
            pos2(lerp(left..=right, fraction as f32), y)
        };
        let painter = ui.painter();
        paint_track(
            painter,
            Rect::from_min_max(pos2(left, y - 2.5), pos2(right, y + 2.5)),
            self.track_colors,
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

/// A rectangle whose two vertical edges carry the endpoint colors.
fn paint_track(painter: &Painter, rect: Rect, [low_end, high_end]: [Color32; 2]) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), low_end);
    mesh.colored_vertex(rect.right_top(), high_end);
    mesh.colored_vertex(rect.right_bottom(), high_end);
    mesh.colored_vertex(rect.left_bottom(), low_end);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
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
                "One standard deviation above and below the {}–{} average. \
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
