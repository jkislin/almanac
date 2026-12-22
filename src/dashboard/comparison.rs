//! The table comparing the selected edition with the editions one and ten years before it.

use crate::{
    archive::{CalendarDay, Edition, Units, Weather},
    layout,
    selection::Selection,
    theme::{self, Palette},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{Align, Color32, Layout, Margin, Ui};

/// Below this width the table uses short headings and drops the row hints.
const COMPACT_BELOW_WIDTH: f32 = 560.0;
/// From this width the title has the "same calendar day" tag beside it.
const TITLE_TAG_MIN_WIDTH: f32 = 162.0;

/// Column widths and wording, which change when the table is squeezed.
struct Table {
    compact: bool,
}

impl Table {
    fn fractions(&self) -> [f32; 5] {
        if self.compact {
            [0.25, 0.17, 0.16, 0.20, 0.22]
        } else {
            [0.28, 0.16, 0.16, 0.20, 0.20]
        }
    }

    fn gap(&self) -> f32 {
        if self.compact {
            4.0
        } else {
            8.0
        }
    }

    fn side_margin(&self) -> i8 {
        if self.compact {
            10
        } else {
            18
        }
    }

    fn headers(&self) -> [&'static str; 5] {
        if self.compact {
            ["YEAR", "HIGH", "LOW", "PRECIP.", "HIGH Δ"]
        } else {
            [
                "EDITION",
                "DAILY HIGH",
                "DAILY LOW",
                "PRECIPITATION",
                "HIGH VS. AVG.",
            ]
        }
    }
}

pub fn show(ui: &mut Ui, selection: &Selection, units: Units) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let table = Table {
        compact: ui.available_width() < COMPACT_BELOW_WIDTH,
    };
    let year = selection.date().year();
    theme::card(ui)
        .inner_margin(Margin::symmetric(table.side_margin(), 10))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 21.0;
            ui.spacing_mut().item_spacing.y = 3.0;
            title(ui, selection);
            ui.add_space(4.0);
            theme::rule(ui);
            layout::columns(ui, &table.fractions(), table.gap(), |columns| {
                for (column, header) in columns.iter_mut().zip(table.headers()) {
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
    let day = CalendarDay::from(selection.date());
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::text(
            format!("Compare editions for {}", day.short_label()),
            theme::display(23.0),
            colors.ink,
        ));
        if ui.available_width() > TITLE_TAG_MIN_WIDTH {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::kicker("SAME CALENDAR DAY", colors.green));
            });
        }
    });
}

/// One year's row. Returns the date if the year's button was clicked.
fn row(
    ui: &mut Ui,
    table: &Table,
    selection: &Selection,
    units: Units,
    year: i32,
    hint: &str,
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let edition = selection.history.in_year(year);
    layout::columns(ui, &table.fractions(), table.gap(), |columns| {
        let opened = edition_cell(&mut columns[0], table, selection, year, hint, edition);
        match edition {
            Some(edition) => {
                let weather = edition.weather;
                let cells = [
                    (units.temp(weather.high_c), colors.ink),
                    (units.temp(weather.low_c), colors.ink),
                    (units.precip(weather.precip_mm), colors.ink),
                    high_versus_average(weather, selection.history.average, units, colors),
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
    table: &Table,
    selection: &Selection,
    year: i32,
    hint: &str,
    edition: Option<Edition>,
) -> Option<NaiveDate> {
    let muted = theme::colors(ui).muted;
    ui.horizontal_wrapped(|ui| {
        let opened = match edition {
            Some(edition) => theme::chip(ui, &year.to_string(), edition.date == selection.date())
                .on_hover_text(format!("Open {}", edition.date.format("%B %-d, %Y")))
                .clicked()
                .then_some(edition.date),
            None => {
                ui.label(theme::text(year.to_string(), theme::strong(12.0), muted));
                None
            }
        };
        if !table.compact {
            ui.label(theme::text(hint, theme::sans(11.0), muted));
        }
        opened
    })
    .inner
}

/// How far the day's high is from average, such as "+5°F", colored warm or cool.
fn high_versus_average(
    weather: Weather,
    average: Option<Weather>,
    units: Units,
    colors: &Palette,
) -> (String, Color32) {
    let Some(average) = average else {
        return ("—".to_owned(), colors.muted);
    };
    let degrees = units.temp_difference(weather.high_c - average.high_c);
    let unit = units.degree_unit();
    match degrees {
        0 => (format!("0{unit}"), colors.muted),
        positive if positive > 0 => (format!("{positive:+}{unit}"), colors.hot),
        negative => (format!("{negative:+}{unit}"), colors.cold),
    }
}
