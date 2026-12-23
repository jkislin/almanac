//! The history card's comparison of the selected year with its neighboring years.

use super::{Entry, HistoryEntries};
use crate::{
    archive::{CalendarDay, Units},
    dashboard::open_date_hint,
    layout,
    theme::{self, Palette},
    weather_data::DailySource,
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    scroll_area::ScrollBarVisibility, style::ScrollStyle, vec2, Align, Color32, Frame, Layout,
    Margin, ScrollArea, TextWrapMode, Ui, UiBuilder,
};

/// Below this width the table uses short headings and hides the notes.
const COMPACT_BELOW_WIDTH: f32 = 560.0;
const TABLE_BODY_HEIGHT: f32 = 224.0;
/// Accommodates both the year button and a forecast or preliminary label without shifting rows.
const ROW_HEIGHT: f32 = 49.0;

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

    fn row<R>(&self, ui: &mut Ui, cells: impl FnOnce(&mut [Ui; 5]) -> R) -> R {
        layout::columns(
            ui,
            self.columns.map(|(_, fraction)| fraction),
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
    theme::card(ui)
        .inner_margin(Margin::symmetric(table.side_margin, 10))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 21.0;
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.style_mut().spacing.scroll = ScrollStyle {
                foreground_color: true,
                ..ScrollStyle::solid()
            };
            title(ui, display, table.show_notes);
            ui.add_space(4.0);
            let header_margin = ui.spacing().scroll.allocated_width() as i8;
            layout::full_width_frame(
                ui,
                Frame::new().inner_margin(Margin {
                    right: header_margin,
                    ..Margin::ZERO
                }),
                |ui| {
                    theme::rule(ui);
                    table.row(ui, |columns| {
                        for (column, (header, _)) in columns.iter_mut().zip(table.columns) {
                            column.label(theme::text(header, theme::strong(10.0), colors.muted));
                        }
                    });
                },
            );
            let years = display.years();
            let id_salt = "history-years";
            let selection_id = ui.make_persistent_id("history-year-selection");
            let recenter = ui.data_mut(|data| {
                data.get_temp_mut_or_default::<Option<NaiveDate>>(selection_id)
                    .replace(display.date())
                    != Some(display.date())
            });
            let mut scroll = ScrollArea::vertical()
                .id_salt(id_salt)
                .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                .max_height(TABLE_BODY_HEIGHT)
                .animated(false)
                .auto_shrink([false, true]);
            let row_count = years.clone().count();
            if recenter {
                let selected_index = (*years.end() - display.date().year()) as f32;
                let stride = ROW_HEIGHT + ui.spacing().item_spacing.y;
                let offset = (selected_index + 0.5) * stride - TABLE_BODY_HEIGHT / 2.0;
                scroll = scroll.vertical_scroll_offset(
                    offset.clamp(
                        0.0,
                        (row_count as f32 * stride
                            - ui.spacing().item_spacing.y
                            - TABLE_BODY_HEIGHT)
                            .max(0.0),
                    ),
                );
            }
            scroll
                .show_rows(ui, ROW_HEIGHT, row_count, |ui, rows| {
                    let mut choice = None;
                    for index in rows {
                        let year = *years.end() - index as i32;
                        let width = ui.available_width();
                        let result = ui
                            .scope_builder(
                                UiBuilder::new()
                                    .max_rect(eframe::egui::Rect::from_min_size(
                                        ui.cursor().min,
                                        vec2(width, ROW_HEIGHT),
                                    ))
                                    .layout(Layout::top_down(Align::Min))
                                    .id_salt(year),
                                |ui| {
                                    // Reserve room for a forecast label in every row.
                                    ui.set_min_width(width);
                                    ui.set_min_height(ROW_HEIGHT);
                                    theme::rule(ui);
                                    row(ui, &table, display, units, year, average_high)
                                },
                            )
                            .inner;
                        choice = result.or(choice);
                    }
                    choice
                })
                .inner
        })
        .inner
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
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let entry = display.in_year(year);
    let offset = year - display.date().year();
    let note = table.show_notes.then(|| year_note(offset));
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
                ui.add(egui_label(note, 11.0, muted));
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
        ui.add(egui_label(tag, 10.0, muted));
    }
    opened
}

fn egui_label(text: impl Into<String>, size: f32, color: Color32) -> eframe::egui::Label {
    eframe::egui::Label::new(theme::text(text, theme::sans(size), color))
        .wrap_mode(TextWrapMode::Truncate)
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
