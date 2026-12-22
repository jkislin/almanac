//! The history card's comparison of the selected year with its neighboring years.

#[cfg(test)]
mod tests;

use crate::{
    archive::{Instance, Units},
    dashboard::open_date_hint,
    layout,
    selection::ArchiveDay,
    theme::{self, Palette},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{Color32, Margin, Ui};
use std::ops::RangeInclusive;

/// Below this width the table uses short headings and hides the notes.
const COMPACT_BELOW_WIDTH: f32 = 560.0;
const YEARS_ON_EACH_SIDE: i32 = 3;

/// The same five columns in both layouts, with shorter headers on narrow screens.
struct TableLayout {
    columns: [(&'static str, f32); 5],
    gap: f32,
    side_margin: i8,
    show_notes: bool,
}

impl TableLayout {
    const WIDE: Self = Self {
        columns: [
            ("INSTANCE", 0.28),
            ("DAILY HIGH", 0.16),
            ("DAILY LOW", 0.16),
            ("PRECIPITATION", 0.20),
            ("HIGH VS. AVG.", 0.20),
        ],
        gap: 8.0,
        side_margin: 18,
        show_notes: true,
    };

    const COMPACT: Self = Self {
        columns: [
            ("YEAR", 0.25),
            ("HIGH", 0.17),
            ("LOW", 0.16),
            ("PRECIP.", 0.20),
            ("HIGH Δ", 0.22),
        ],
        gap: 4.0,
        side_margin: 10,
        show_notes: false,
    };

    fn row<R>(&self, ui: &mut Ui, cells: impl FnOnce(&mut [Ui]) -> R) -> R {
        layout::columns(
            ui,
            &self.columns.map(|(_, fraction)| fraction),
            self.gap,
            cells,
        )
    }
}

pub(super) fn show(ui: &mut Ui, selection: &ArchiveDay<'_>, units: Units) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let table = if ui.available_width() < COMPACT_BELOW_WIDTH {
        TableLayout::COMPACT
    } else {
        TableLayout::WIDE
    };
    let years = comparison_years(selection.date().year(), selection.history.years());
    theme::card(ui)
        .inner_margin(Margin::symmetric(table.side_margin, 10))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 21.0;
            ui.spacing_mut().item_spacing.y = 3.0;
            title(ui, selection, table.show_notes);
            ui.add_space(4.0);
            theme::rule(ui);
            table.row(ui, |columns| {
                for (column, (header, _)) in columns.iter_mut().zip(table.columns) {
                    column.label(theme::text(header, theme::strong(10.0), colors.muted));
                }
            });
            let mut choice = None;
            for year in years.rev() {
                theme::rule(ui);
                choice = row(ui, &table, selection, units, year).or(choice);
            }
            choice
        })
        .inner
}

/// A window of up to seven calendar years, shifted inward at either end of the archive.
fn comparison_years(selected_year: i32, archive_years: RangeInclusive<i32>) -> RangeInclusive<i32> {
    let (&first, &last) = (archive_years.start(), archive_years.end());
    let span = (2 * YEARS_ON_EACH_SIDE).min(last - first);
    let start = (selected_year - YEARS_ON_EACH_SIDE).clamp(first, last - span);
    start..=start + span
}

fn title(ui: &mut Ui, selection: &ArchiveDay<'_>, show_day_tag: bool) {
    let colors = theme::colors(ui);
    let day = selection.calendar_day();
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::text(
            format!("Compare years for {}", day.short_label()),
            theme::display(23.0),
            colors.ink,
        ));
        if show_day_tag {
            layout::right_to_left(ui, |ui| {
                ui.label(theme::kicker("SAME CALENDAR DAY", colors.green));
            });
        }
    });
}

/// One year's row. Returns the date if the year's button was clicked.
fn row(
    ui: &mut Ui,
    table: &TableLayout,
    selection: &ArchiveDay<'_>,
    units: Units,
    year: i32,
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let history = selection.history;
    let instance = history.in_year(year);
    let offset = year - selection.date().year();
    let note = table.show_notes.then(|| year_note(offset));
    table.row(ui, |columns| {
        let opened = year_cell(
            &mut columns[0],
            year,
            instance,
            offset == 0,
            note,
            instance.is_some_and(|instance| selection.is_preliminary(instance.date)),
        );
        match instance {
            Some(instance) => {
                let weather = instance.weather;
                let cells = [
                    (units.format_temperature(weather.high_c), colors.ink),
                    (units.format_temperature(weather.low_c), colors.ink),
                    (units.format_precipitation(weather.precip_mm), colors.ink),
                    high_versus_average(
                        weather.high_c,
                        history.baseline.map(|baseline| baseline.high.average_c),
                        units,
                        colors,
                    ),
                ];
                for (column, (text, color)) in columns[1..].iter_mut().zip(cells) {
                    column.add_space(3.0);
                    column.label(theme::text(text, theme::sans(12.0), color));
                }
            }
            None => {
                for column in &mut columns[1..] {
                    column
                        .label(theme::text("—", theme::sans(12.0), colors.muted))
                        .on_hover_text("No instance for this day in that year");
                }
            }
        }
        opened
    })
}

fn year_note(offset: i32) -> String {
    if offset == 0 {
        return "Selected".to_owned();
    }
    let count = offset.abs();
    let unit = if count == 1 { "year" } else { "years" };
    let direction = if offset > 0 { "later" } else { "earlier" };
    format!("{count} {unit} {direction}")
}

/// The year is a button only when there is an instance to open.
fn year_cell(
    ui: &mut Ui,
    year: i32,
    instance: Option<Instance>,
    selected: bool,
    note: Option<String>,
    preliminary: bool,
) -> Option<NaiveDate> {
    let muted = theme::colors(ui).muted;
    ui.horizontal_wrapped(|ui| {
        let opened = match instance {
            Some(instance) => theme::chip(
                ui,
                &format!("{year}{}", if preliminary { "*" } else { "" }),
                selected,
            )
            .on_hover_text(if preliminary {
                format!(
                    "{} · Preliminary RCC ACIS observation",
                    open_date_hint(instance.date)
                )
            } else {
                open_date_hint(instance.date)
            })
            .clicked()
            .then_some(instance.date),
            None => {
                ui.label(theme::text(year.to_string(), theme::strong(12.0), muted));
                None
            }
        };
        if let Some(note) = note {
            ui.label(theme::text(note, theme::sans(11.0), muted));
        }
        opened
    })
    .inner
}

/// How far the day's high is from average, such as "+5°F", colored warm or cool.
fn high_versus_average(
    high_c: f64,
    average: Option<f64>,
    units: Units,
    colors: &Palette,
) -> (String, Color32) {
    let Some(average) = average else {
        return ("—".to_owned(), colors.muted);
    };
    let degrees = units.round_temperature_difference(high_c - average);
    let unit = units.degree_unit();
    match degrees {
        0 => (format!("0{unit}"), colors.muted),
        positive if positive > 0 => (format!("{positive:+}{unit}"), colors.hot),
        negative => (format!("{negative:+}{unit}"), colors.cold),
    }
}
