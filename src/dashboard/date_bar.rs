//! Date and period controls for the city header.

use crate::{
    archive::{
        max_days_in_month, CalendarDay, CalendarWeek, DateSpan, Resolution, Season, FIRST_DATE,
        FIRST_YEAR,
    },
    icons::Icon,
    selection::Selection,
    theme,
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{vec2, Button, ComboBox, Grid, Ui};

#[cfg(test)]
mod tests;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MONTH_MENU: GridMenu = GridMenu {
    id: "calendar-month",
    button_width: 60.0,
    popup_height: None,
    columns: 4,
    cell_size: [40.0, 28.0],
    row_gap: 4.0,
};
const DAY_MENU: GridMenu = GridMenu {
    id: "calendar-day",
    button_width: 48.0,
    popup_height: None,
    columns: 7,
    cell_size: [26.0, 28.0],
    row_gap: 4.0,
};
const YEAR_MENU: GridMenu = GridMenu {
    id: "archive-year",
    button_width: 72.0,
    popup_height: Some(375.0),
    columns: 5,
    cell_size: [42.0, 25.0],
    row_gap: 3.0,
};

const WEEK_MENU: GridMenu = GridMenu {
    id: "archive-week",
    button_width: 88.0,
    popup_height: Some(375.0),
    columns: 5,
    cell_size: [42.0, 25.0],
    row_gap: 3.0,
};

const SEASON_MENU: GridMenu = GridMenu {
    id: "archive-season",
    button_width: 88.0,
    popup_height: None,
    columns: 2,
    cell_size: [78.0, 28.0],
    row_gap: 4.0,
};

pub(super) fn show(ui: &mut Ui, selection: &Selection) -> Option<NaiveDate> {
    match selection.resolution() {
        Resolution::Day => day_controls(ui, selection),
        _ => period_controls(ui, selection),
    }
}

fn day_controls(ui: &mut Ui, selection: &Selection) -> Option<NaiveDate> {
    let date = selection.date();
    let through = selection.last_selectable_date();
    ui.label(theme::text(
        long_date(date),
        theme::display(24.0),
        theme::colors(ui).ink,
    ));
    ui.horizontal_wrapped(|ui| {
        let day = month_and_day(ui, date, through);
        let year = year_menu(ui, date, through);
        let today = theme::chip(ui, "Today", selection.is_today())
            .on_hover_text("Return to the current day in this city")
            .clicked()
            .then_some(selection.today());
        today.or(day).or(year)
    })
    .inner
}

fn period_controls(ui: &mut Ui, selection: &Selection) -> Option<NaiveDate> {
    let date = selection.date();
    let today = selection.today();
    let resolution = selection.resolution();
    let span = selection.period();
    let year = span.year();
    let colors = theme::colors(ui);
    let period = period_label(resolution, date);
    let dates = date_span_label(span);
    let (title, subtitle) = if resolution == Resolution::Week {
        (format!("{dates}, {year}"), period.clone())
    } else {
        (format!("{period} {year}"), dates)
    };
    ui.label(theme::text(title, theme::display(24.0), colors.ink));
    ui.label(theme::text(subtitle, theme::sans(11.5), colors.muted));

    ui.horizontal_wrapped(|ui| {
        Icon::Calendar.show(ui, vec2(21.0, 28.0), 19.0, colors.green);
        let menu = match resolution {
            Resolution::Week => &WEEK_MENU,
            Resolution::Month => &MONTH_MENU,
            Resolution::Season => &SEASON_MENU,
            Resolution::Day => unreachable!("days are picked with month and day controls"),
        };
        let choices = resolution
            .spans_in_year(year)
            .filter(|span| span.start <= today && span.end >= FIRST_DATE)
            .map(|span| {
                (
                    picker_label(resolution, span.start),
                    span.start,
                    Some(date_span_label(span)),
                )
            });
        let kind = resolution.period_name();
        let picked_period = menu.show(
            ui,
            picker_label(resolution, date),
            choices,
            span.start,
            &format!("Choose {kind}"),
        );
        let through = resolution.year_of(today);
        let years = (FIRST_YEAR..=through).rev().filter_map(|year| {
            let span = resolution.in_year(date, year)?;
            (span.start <= today && span.end >= FIRST_DATE)
                .then(|| (year.to_string(), span.start, None))
        });
        let picked_year = YEAR_MENU.show(
            ui,
            year.to_string(),
            years,
            span.start,
            &format!("Choose year for this {kind}"),
        );
        let current = theme::chip(ui, &format!("This {kind}"), span.contains(today))
            .on_hover_text(format!("Return to the current {kind} in this city"))
            .clicked()
            .then_some(today);
        current
            .or(picked_period)
            .or(picked_year)
            .map(|date| date.max(FIRST_DATE))
    })
    .inner
}

pub(super) fn period_label(resolution: Resolution, date: NaiveDate) -> String {
    match resolution {
        Resolution::Day => date.format("%B %-d").to_string(),
        Resolution::Week => format!("Week {}", CalendarWeek::from(date).number()),
        Resolution::Month => date.format("%B").to_string(),
        Resolution::Season => Season::from(date).label().to_owned(),
    }
}

fn picker_label(resolution: Resolution, date: NaiveDate) -> String {
    match resolution {
        Resolution::Week => CalendarWeek::from(date).number().to_string(),
        Resolution::Month => date.format("%b").to_string(),
        _ => period_label(resolution, date),
    }
}

pub(super) fn date_span_label(span: DateSpan) -> String {
    if span.start.year() != span.end.year() {
        format!(
            "{}–{}",
            span.start.format("%b %-d, %Y"),
            span.end.format("%b %-d, %Y")
        )
    } else if span.start.month() == span.end.month() {
        format!("{}–{}", span.start.format("%b %-d"), span.end.day())
    } else {
        format!(
            "{}–{}",
            span.start.format("%b %-d"),
            span.end.format("%b %-d")
        )
    }
}

fn long_date(date: NaiveDate) -> String {
    let day = date.day();
    let suffix = match day {
        1 | 21 | 31 => "st",
        2 | 22 => "nd",
        3 | 23 => "rd",
        _ => "th",
    };
    format!("{} {day}{suffix}, {}", date.format("%B"), date.year())
}

/// Keep month and day together even if the year or Today wraps on a very narrow window.
fn month_and_day(ui: &mut Ui, date: NaiveDate, through: NaiveDate) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        Icon::Calendar.show(ui, vec2(21.0, 28.0), 19.0, colors.green);

        let current_month = date.month();
        let month = MONTH_MENU
            .show(
                ui,
                MONTHS[current_month as usize - 1].to_owned(),
                MONTHS
                    .iter()
                    .zip(1_u32..)
                    .map(|(name, number)| ((*name).to_owned(), number, None)),
                current_month,
                "Choose month",
            )
            .unwrap_or(current_month);

        // A month change can leave the day too large (Jan 31 → Feb).
        let last_day = max_days_in_month(month);
        let current_day = date.day().min(last_day);
        let day = DAY_MENU
            .show(
                ui,
                current_day.to_string(),
                (1..=last_day).map(|day| (day.to_string(), day, None)),
                current_day,
                "Choose day",
            )
            .unwrap_or(current_day);

        if (month, day) == (date.month(), date.day()) {
            None
        } else {
            resolve_day(CalendarDay::new(month, day)?, date, through)
        }
    })
    .inner
}

fn year_menu(ui: &mut Ui, date: NaiveDate, through: NaiveDate) -> Option<NaiveDate> {
    let calendar_day = CalendarDay::from(date);
    let choices = (FIRST_YEAR..=through.year()).rev().filter_map(|year| {
        // The newest year plus an in-range month/day lets users reach forecasts over New Year's.
        // Non-leap years still aren't choices for February 29.
        let day = calendar_day.in_year(year)?.min(through);
        Some((year.to_string(), day, None))
    });
    YEAR_MENU.show(ui, date.year().to_string(), choices, date, "Choose year")
}

fn resolve_day(day: CalendarDay, date: NaiveDate, through: NaiveDate) -> Option<NaiveDate> {
    if let Some(in_year) = day.in_year(date.year()) {
        if in_year <= through {
            return Some(in_year);
        }
        if date.year() == through.year() {
            return Some(through);
        }
    }
    day.resolve(date.year(), through)
}

/// A drop-down whose choices are laid out as a grid of small buttons.
struct GridMenu {
    id: &'static str,
    /// Width of the closed drop-down.
    button_width: f32,
    /// Height of the open list; `None` uses egui's default.
    popup_height: Option<f32>,
    columns: usize,
    /// Size of each choice's button.
    cell_size: [f32; 2],
    row_gap: f32,
}

impl GridMenu {
    /// Shows the drop-down labeled `label`. Returns the choice clicked this frame, if any.
    fn show<T: PartialEq>(
        &self,
        ui: &mut Ui,
        label: String,
        choices: impl Iterator<Item = (String, T, Option<String>)>,
        current: T,
        hint: &str,
    ) -> Option<T> {
        let ink = theme::colors(ui).ink;
        let mut combo = ComboBox::from_id_salt(self.id)
            .width(self.button_width)
            .selected_text(theme::text(label, theme::strong(13.0), ink));
        if let Some(height) = self.popup_height {
            // Leave room for the popup frame. In a short window even the larger side
            // may not fit every row, so cap the scroll region to that side.
            let screen = ui.ctx().screen_rect();
            let top = ui.next_widget_position().y;
            let below = screen.bottom() - top - ui.spacing().interact_size.y - 18.0;
            let above = top - screen.top() - 18.0;
            combo = combo.height(height.min(if below >= 120.0 {
                below
            } else {
                below.max(above).max(48.0)
            }));
        }
        let response = combo.show_ui(ui, |ui| {
            ui.spacing_mut().interact_size.y = self.cell_size[1];
            ui.spacing_mut().button_padding.x = 5.0;
            Grid::new((self.id, "grid"))
                .spacing(vec2(6.0, self.row_gap))
                .show(ui, |ui| {
                    let mut picked = None;
                    for (index, (text, value, hint)) in choices.enumerate() {
                        let button = Button::new(theme::text(text, theme::strong(12.0), ink))
                            .selected(value == current)
                            .corner_radius(6);
                        let mut response = ui.add_sized(self.cell_size, button);
                        if let Some(hint) = hint {
                            response = response.on_hover_text(hint);
                        }
                        if response.clicked() {
                            picked = Some(value);
                            ui.close_menu();
                        }
                        if (index + 1) % self.columns == 0 {
                            ui.end_row();
                        }
                    }
                    picked
                })
                .inner
        });
        let picked = response.inner.flatten();
        response.response.on_hover_text(hint);
        picked
    }
}
