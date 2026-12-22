//! The history card's comparison of the selected year with its neighboring years.

#[cfg(test)]
mod tests;

use super::{Entry, HistoryEntries};
use crate::{
    archive::{CalendarDay, DailySource, Units},
    dashboard::open_date_hint,
    layout,
    theme::{self, Palette},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{Color32, ComboBox, Margin, Ui};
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

pub(super) fn show(
    ui: &mut Ui,
    display: &HistoryEntries,
    units: Units,
    average_high: Option<f64>,
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let table = if ui.available_width() < COMPACT_BELOW_WIDTH {
        TableLayout::COMPACT
    } else {
        TableLayout::WIDE
    };
    let years = comparison_years(display.date().year(), display.years());
    let current_year = display.current_year();
    let pinned_year = (!years.contains(&current_year) && display.in_year(current_year).is_some())
        .then_some(current_year);
    theme::card(ui)
        .inner_margin(Margin::symmetric(table.side_margin, 10))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 21.0;
            ui.spacing_mut().item_spacing.y = 3.0;
            title(ui, display, table.show_notes);
            ui.add_space(4.0);
            theme::rule(ui);
            table.row(ui, |columns| {
                for (column, (header, _)) in columns.iter_mut().zip(table.columns) {
                    column.label(theme::text(header, theme::strong(10.0), colors.muted));
                }
            });
            let mut choice = None;
            if let Some(year) = pinned_year {
                theme::rule(ui);
                choice = row(ui, &table, display, units, year, average_high, true);
            }
            for year in years.clone().rev() {
                theme::rule(ui);
                choice = row(ui, &table, display, units, year, average_high, false).or(choice);
            }
            let other_entries = || {
                display.entries().iter().filter(|entry| {
                    let year = entry.date.year();
                    !years.contains(&year) && Some(year) != pinned_year
                })
            };
            if other_entries().next().is_some() {
                ComboBox::from_id_salt("other-history-years")
                    .selected_text("Other years")
                    .height(250.0)
                    .show_ui(ui, |ui| {
                        for entry in other_entries() {
                            let reading = entry.reading;
                            let suffix = match reading.source {
                                DailySource::Acis => " (preliminary)",
                                DailySource::Forecast | DailySource::ArchivedForecast => {
                                    " (forecast)"
                                }
                                _ => "",
                            };
                            let label = format!(
                                "{}  ·  {} / {}{suffix}",
                                entry.date.year(),
                                temperature(reading.high_c, units),
                                temperature(reading.low_c, units)
                            );
                            if ui
                                .selectable_label(false, label)
                                .on_hover_text(reading.day_type())
                                .clicked()
                            {
                                choice = Some(entry.date);
                                ui.close_menu();
                            }
                        }
                    });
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

fn title(ui: &mut Ui, display: &HistoryEntries, show_day_tag: bool) {
    let colors = theme::colors(ui);
    let day = CalendarDay::from(display.date());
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
    display: &HistoryEntries,
    units: Units,
    year: i32,
    average_high: Option<f64>,
    pinned: bool,
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let entry = display.in_year(year);
    let offset = year - display.date().year();
    let note = if pinned {
        Some("Current".to_owned())
    } else {
        table.show_notes.then(|| year_note(offset))
    };
    table.row(ui, |columns| {
        let opened = year_cell(&mut columns[0], year, entry, offset == 0, note);
        match entry {
            Some(entry) => {
                let reading = entry.reading;
                let cells = [
                    (temperature(reading.high_c, units), colors.ink),
                    (temperature(reading.low_c, units), colors.ink),
                    (units.format_precipitation(reading.precip_mm), colors.ink),
                    reading.high_c.map_or_else(
                        || ("—".to_owned(), colors.muted),
                        |high| high_versus_average(high, average_high, units, colors),
                    ),
                ];
                for (index, (column, (text, color))) in
                    columns[1..].iter_mut().zip(cells).enumerate()
                {
                    column.add_space(3.0);
                    let label = column.label(theme::text(text, theme::sans(12.0), color));
                    if reading.is_forecast() && index == 1 {
                        label.on_hover_text(reading.low_label());
                    }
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

fn temperature(value: Option<f64>, units: Units) -> String {
    value.map_or_else(|| "—".to_owned(), |value| units.format_temperature(value))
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

/// A date can open an observation or forecast. Keep estimates labelled at every width.
fn year_cell(
    ui: &mut Ui,
    year: i32,
    entry: Option<Entry>,
    selected: bool,
    note: Option<String>,
) -> Option<NaiveDate> {
    let muted = theme::colors(ui).muted;
    let opened = ui
        .horizontal_wrapped(|ui| {
            let opened = match entry {
                Some(entry) => theme::chip(
                    ui,
                    &format!("{year}{}", if entry.reading.marked() { "*" } else { "" }),
                    selected,
                )
                .on_hover_text(if entry.reading.source != DailySource::Automatic {
                    format!(
                        "{} · {}",
                        open_date_hint(entry.date),
                        entry.reading.day_type()
                    )
                } else {
                    open_date_hint(entry.date)
                })
                .clicked()
                .then_some(entry.date),
                None => {
                    ui.label(theme::text(year.to_string(), theme::strong(12.0), muted));
                    None
                }
            };
            if let Some(note) = note.filter(|_| !entry.is_some_and(|entry| entry.reading.marked()))
            {
                ui.label(theme::text(note, theme::sans(11.0), muted));
            }
            opened
        })
        .inner;
    if let Some(tag) = entry.and_then(|entry| match entry.reading.source {
        DailySource::Acis => Some("Preliminary"),
        DailySource::Forecast => Some("Forecast"),
        DailySource::ArchivedForecast => Some("Archived forecast"),
        _ => None,
    }) {
        ui.label(theme::text(tag, theme::sans(10.0), muted));
    }
    opened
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
