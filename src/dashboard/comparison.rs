//! The table comparing the selected edition with the editions one and ten years before it.

use super::open_date_hint;
use crate::{
    archive::{Edition, Units, Weather},
    layout,
    selection::Selection,
    theme::{self, Palette},
};
use chrono::NaiveDate;
use eframe::egui::{Color32, Margin, Ui};

/// Below this width the table uses short headings and drops the row hints.
const COMPACT_BELOW_WIDTH: f32 = 560.0;
/// From this width the title has the "same calendar day" tag beside it.
const TITLE_TAG_MIN_WIDTH: f32 = 162.0;

/// The same five columns in both layouts, with shorter headers on narrow screens.
struct TableLayout {
    columns: [(&'static str, f32); 5],
    gap: f32,
    side_margin: i8,
    show_year_notes: bool,
}

impl TableLayout {
    const WIDE: Self = Self {
        columns: [
            ("EDITION", 0.28),
            ("DAILY HIGH", 0.16),
            ("DAILY LOW", 0.16),
            ("PRECIPITATION", 0.20),
            ("HIGH VS. AVG.", 0.20),
        ],
        gap: 8.0,
        side_margin: 18,
        show_year_notes: true,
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
        show_year_notes: false,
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

pub(super) fn show(ui: &mut Ui, selection: &Selection, units: Units) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let table = if ui.available_width() < COMPACT_BELOW_WIDTH {
        TableLayout::COMPACT
    } else {
        TableLayout::WIDE
    };
    let year = selection.edition().year();
    theme::card(ui)
        .inner_margin(Margin::symmetric(table.side_margin, 10))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 21.0;
            ui.spacing_mut().item_spacing.y = 3.0;
            title(ui, selection);
            ui.add_space(4.0);
            theme::rule(ui);
            table.row(ui, |columns| {
                for (column, (header, _)) in columns.iter_mut().zip(table.columns) {
                    column.label(theme::text(header, theme::strong(10.0), colors.muted));
                }
            });
            let mut choice = None;
            for (year, hint) in [
                (year, "Selected"),
                (year - 1, "1 year earlier"),
                (year - 10, "10 years earlier"),
            ] {
                theme::rule(ui);
                choice = row(ui, &table, selection, units, year, hint).or(choice);
            }
            choice
        })
        .inner
}

fn title(ui: &mut Ui, selection: &Selection) {
    let colors = theme::colors(ui);
    let day = selection.calendar_day();
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::text(
            format!("Compare years for {}", day.short_label()),
            theme::display(23.0),
            colors.ink,
        ));
        if ui.available_width() > TITLE_TAG_MIN_WIDTH {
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
    selection: &Selection,
    units: Units,
    year: i32,
    hint: &str,
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let history = selection.history();
    let edition = history.in_year(year);
    let hint = table.show_year_notes.then_some(hint);
    table.row(ui, |columns| {
        let opened = edition_cell(&mut columns[0], selection.date(), year, hint, edition);
        match edition {
            Some(edition) => {
                let weather = edition.weather;
                let cells = [
                    (units.format_temperature(weather.high_c), colors.ink),
                    (units.format_temperature(weather.low_c), colors.ink),
                    (units.format_precipitation(weather.precip_mm), colors.ink),
                    high_versus_average(weather.high_c, history.average(), units, colors),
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
                        .on_hover_text("No edition for this day in that year");
                }
            }
        }
        opened
    })
}

/// The row's first cell: the year as a button (or plain text when there is no edition) and a hint.
fn edition_cell(
    ui: &mut Ui,
    selected_date: NaiveDate,
    year: i32,
    hint: Option<&str>,
    edition: Option<Edition>,
) -> Option<NaiveDate> {
    let muted = theme::colors(ui).muted;
    ui.horizontal_wrapped(|ui| {
        let opened = match edition {
            Some(edition) => theme::chip(ui, &year.to_string(), edition.date == selected_date)
                .on_hover_text(open_date_hint(edition.date))
                .clicked()
                .then_some(edition.date),
            None => {
                ui.label(theme::text(year.to_string(), theme::strong(12.0), muted));
                None
            }
        };
        if let Some(hint) = hint {
            ui.label(theme::text(hint, theme::sans(11.0), muted));
        }
        opened
    })
    .inner
}

/// How far the day's high is from average, such as "+5°F", colored warm or cool.
fn high_versus_average(
    high_c: f64,
    average: Option<Weather>,
    units: Units,
    colors: &Palette,
) -> (String, Color32) {
    let Some(average) = average else {
        return ("—".to_owned(), colors.muted);
    };
    let degrees = units.round_temperature_difference(high_c - average.high_c);
    let unit = units.degree_unit();
    match degrees {
        0 => (format!("0{unit}"), colors.muted),
        positive if positive > 0 => (format!("{positive:+}{unit}"), colors.hot),
        negative => (format!("{negative:+}{unit}"), colors.cold),
    }
}
