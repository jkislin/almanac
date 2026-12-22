//! The dark "vs average" panel: the selected edition beside the day's average.

use crate::{
    archive::{Units, Weather, BASELINE_YEARS},
    layout,
    selection::Selection,
    theme::{self, FOREST, ON_FOREST, ON_FOREST_MUTED},
};
use eframe::egui::{
    lerp, pos2, vec2, Align, Align2, Color32, Frame, Layout, Margin, Sense, Stroke, Ui,
};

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

pub fn show(ui: &mut Ui, selection: &Selection, units: Units) {
    let width = ui.available_width();
    let compact = width < COMPACT_BELOW_WIDTH;
    let pad = if compact { 14 } else { 19 };
    Frame::new()
        .fill(FOREST)
        .corner_radius(12)
        .inner_margin(Margin::symmetric(pad, 10))
        .show(ui, |ui| {
            ui.set_width(width - 2.0 * f32::from(pad));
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
    let years = (BASELINE_YEARS.start(), BASELINE_YEARS.end());
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::kicker(
            format!("SELECTED EDITION  /  {}", selection.date().format("%Y")),
            ON_FOREST_MUTED,
        ));
        if ui.available_width() >= BASELINE_NOTE_MIN_WIDTH && selection.history.average.is_some() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::text(
                    format!("{}–{} baseline", years.0, years.1),
                    theme::sans(11.0),
                    ON_FOREST_MUTED,
                ))
                .on_hover_text(format!(
                    "Average of {} simulated editions from {} through {}",
                    selection.history.baseline_edition_count(),
                    years.0,
                    years.1
                ));
            });
        }
    });
}

/// "Today vs average" (or "This day vs average") with how far the high and low are from average.
fn title(ui: &mut Ui, selection: &Selection, width: f32, compact: bool, units: Units) {
    let weather = selection.edition.weather;
    let average = selection.history.average;
    let blurbs_beside_title = width >= BLURBS_BESIDE_TITLE_MIN_WIDTH;
    ui.horizontal(|ui| {
        ui.label(theme::text(
            if selection.date() == selection.today {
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
        let degrees = units.temp_difference(difference);
        let unit = units.degree_unit();
        let (label, color) = match degrees.cmp(&0) {
            std::cmp::Ordering::Greater => (format!("{name} {degrees}{unit} warmer"), WARMER),
            std::cmp::Ordering::Less => (format!("{name} {}{unit} cooler", degrees.abs()), COOLER),
            std::cmp::Ordering::Equal => (format!("{name} near average"), ON_FOREST_MUTED),
        };
        theme::badge(
            ui,
            theme::text(label, theme::strong(11.5), color),
            BLURB_BACKGROUND,
        );
    }
}

/// The edition's high, low and precipitation, each over the day's average.
fn values(ui: &mut Ui, selection: &Selection, units: Units, compact: bool) {
    let weather = selection.edition.weather;
    let average = selection.history.average;
    let columns = [
        (
            "DAILY HIGH",
            units.temp(weather.high_c),
            average.map(|average| units.temp(average.high_c)),
        ),
        (
            "DAILY LOW",
            units.temp(weather.low_c),
            average.map(|average| units.temp(average.low_c)),
        ),
        (
            "PRECIPITATION",
            units.precip(weather.precip_mm),
            average.map(|average| units.precip(average.precip_mm)),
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
            let note = average.map_or("No average".to_owned(), |text| format!("Avg. {text}"));
            cell.label(theme::text(note, theme::sans(11.5), ON_FOREST_MUTED));
        }
    });
}

/// A bar spanning the day's lowest to highest high, marking the average and the selected edition.
fn high_range(ui: &mut Ui, selection: &Selection, units: Units) {
    let records = &selection.history.records;
    let lowest = records.lowest_high.weather.high_c;
    let highest = records.highest_high.weather.high_c;
    let selected = selection.edition.weather.high_c;
    let average = selection.history.average.map(|average| average.high_c);

    ui.horizontal_wrapped(|ui| {
        ui.label(theme::kicker("HIGHS ACROSS THE ARCHIVE", ON_FOREST_MUTED));
        if ui.available_width() >= RANGE_KEY_MIN_WIDTH {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
        format!("{} lowest high", units.temp(lowest)),
        theme::sans(10.5),
        ON_FOREST_MUTED,
    );
    ui.painter().text(
        labels.right_center(),
        Align2::RIGHT_CENTER,
        format!("{} highest high", units.temp(highest)),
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
