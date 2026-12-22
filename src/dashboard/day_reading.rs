//! The dark "vs average" panel: the selected instance beside the day's average.

use crate::{
    archive::{Units, Weather, BASELINE_YEARS},
    layout,
    selection::Selection,
    theme::{self, FOREST, ON_FOREST, ON_FOREST_MUTED},
};
use eframe::egui::{lerp, pos2, vec2, Align2, Color32, Frame, Margin, Sense, Stroke, Ui};
use std::cmp::Ordering;

/// Below this width the panel uses smaller type and padding.
const COMPACT_BELOW_WIDTH: f32 = 425.0;
/// From this width the high and low blurbs sit beside the title; narrower, they wrap below it.
const BLURBS_BESIDE_TITLE_MIN_WIDTH: f32 = 620.0;
/// Widths needed for the baseline note and the key of the range bar.
const BASELINE_NOTE_MIN_WIDTH: f32 = 168.0;
const RANGE_KEY_MIN_WIDTH: f32 = 110.0;

const WARMER: Color32 = Color32::from_rgb(249, 209, 159);
const COOLER: Color32 = Color32::from_rgb(186, 222, 242);
const BLURB_BACKGROUND: Color32 = Color32::from_rgb(53, 82, 68);
const GOLD: Color32 = Color32::from_rgb(246, 199, 127);
const RANGE_TRACK: Color32 = Color32::from_rgb(89, 121, 103);

pub(super) fn show(ui: &mut Ui, selection: &Selection, units: Units) {
    let width = ui.available_width();
    let compact = width < COMPACT_BELOW_WIDTH;
    let pad = if compact { 14 } else { 19 };
    let frame = Frame::new()
        .fill(FOREST)
        .corner_radius(12)
        .inner_margin(Margin::symmetric(pad, 10));
    layout::full_width_frame(ui, frame, |ui| {
        ui.spacing_mut().interact_size.y = 17.0;
        ui.spacing_mut().item_spacing.y = 3.0;
        header(ui, selection);
        title(ui, selection, width, compact, units);
        ui.add_space(3.0);
        values(ui, selection, units, compact);
        ui.add_space(4.0);
        high_range(ui, selection, units);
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

/// The instance's high, low and precipitation, each over the day's average.
fn values(ui: &mut Ui, selection: &Selection, units: Units, compact: bool) {
    let weather = selection.instance().weather;
    let average = selection.history().average();
    let columns = [
        (
            "DAILY HIGH",
            units.format_temperature(weather.high_c),
            average.map(|average| units.format_temperature(average.high_c)),
        ),
        (
            "DAILY LOW",
            units.format_temperature(weather.low_c),
            average.map(|average| units.format_temperature(average.low_c)),
        ),
        (
            "PRECIPITATION",
            units.format_precipitation(weather.precip_mm),
            average.map(|average| units.format_precipitation(average.precip_mm)),
        ),
    ];
    layout::columns(ui, &[0.31, 0.31, 0.38], 8.0, |cells| {
        for (cell, (label, value, average)) in cells.iter_mut().zip(columns) {
            cell.label(theme::text(
                label,
                theme::strong(if compact { 9.0 } else { 10.5 }),
                ON_FOREST_MUTED,
            ));
            cell.label(theme::text(
                value,
                theme::display(if compact { 26.0 } else { 36.0 }),
                ON_FOREST,
            ));
            let note = match average {
                Some(text) => format!("Avg. {text}"),
                None => "No average".to_owned(),
            };
            cell.label(theme::text(note, theme::sans(11.5), ON_FOREST_MUTED));
        }
    });
}

/// A bar spanning the day's lowest to highest high, marking the average and the selected instance.
fn high_range(ui: &mut Ui, selection: &Selection, units: Units) {
    let history = selection.history();
    let records = &history.records;
    let lowest = records.lowest_high.weather.high_c;
    let highest = records.highest_high.weather.high_c;
    let selected = selection.instance().weather.high_c;
    let average = history.average().map(|average| average.high_c);

    ui.horizontal_wrapped(|ui| {
        ui.label(theme::kicker("HIGHS ACROSS THE ARCHIVE", ON_FOREST_MUTED));
        if ui.available_width() >= RANGE_KEY_MIN_WIDTH {
            layout::right_to_left(ui, |ui| {
                key_item(ui, "Selected", GOLD, Mark::Dot);
                if average.is_some() {
                    key_item(ui, "Avg.", ON_FOREST_MUTED, Mark::Tick);
                }
            });
        }
    });

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
    let (left, right, y) = (rect.left() + 5.0, rect.right() - 5.0, rect.center().y);
    let position = |value: f64| {
        let fraction = if (highest - lowest).abs() > f64::EPSILON {
            ((value - lowest) / (highest - lowest)).clamp(0.0, 1.0)
        } else {
            0.5
        };
        pos2(lerp(left..=right, fraction as f32), y)
    };
    ui.painter().line_segment(
        [pos2(left, y), pos2(right, y)],
        Stroke::new(5.0, RANGE_TRACK),
    );
    if let Some(average) = average {
        let tick = position(average);
        ui.painter().line_segment(
            [tick - vec2(0.0, 6.0), tick + vec2(0.0, 6.0)],
            Stroke::new(2.0, ON_FOREST_MUTED),
        );
    }
    ui.painter()
        .circle(position(selected), 5.7, GOLD, Stroke::new(1.0, FOREST));

    let (labels, _) = ui.allocate_exact_size(vec2(ui.available_width(), 15.0), Sense::hover());
    ui.painter().text(
        labels.left_center(),
        Align2::LEFT_CENTER,
        format!("{} lowest high", units.format_temperature(lowest)),
        theme::sans(10.5),
        ON_FOREST_MUTED,
    );
    ui.painter().text(
        labels.right_center(),
        Align2::RIGHT_CENTER,
        format!("{} highest high", units.format_temperature(highest)),
        theme::sans(10.5),
        ON_FOREST_MUTED,
    );
}

/// The shape used for a marker on the range bar.
enum Mark {
    Dot,
    Tick,
}

/// One entry of the range bar's key: a word followed by the marker it stands for.
fn key_item(ui: &mut Ui, label: &str, color: Color32, mark: Mark) {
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
        }
    });
}
