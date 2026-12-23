//! The selected month, day, and year, with a shortcut back to the city's Today.

use crate::{
    archive::{max_days_in_month, CalendarDay, DataMode, FIRST_YEAR},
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

pub(super) fn show(ui: &mut Ui, selection: &Selection, mode: DataMode) -> Option<NaiveDate> {
    let date = selection.date();
    let through = selection.last_selectable_date(mode);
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
                    .map(|(name, number)| ((*name).to_owned(), number)),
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
                (1..=last_day).map(|day| (day.to_string(), day)),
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
        Some((year.to_string(), day))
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
        choices: impl Iterator<Item = (String, T)>,
        current: T,
        hint: &str,
    ) -> Option<T> {
        let ink = theme::colors(ui).ink;
        let mut combo = ComboBox::from_id_salt(self.id)
            .width(self.button_width)
            .selected_text(theme::text(label, theme::strong(13.0), ink));
        if let Some(height) = self.popup_height {
            // Scroll the year grid rather than flipping it above the heading when there's
            // already room for a useful menu below. Leave space for the popup's frame.
            let below = ui.ctx().screen_rect().bottom()
                - ui.next_widget_position().y
                - ui.spacing().interact_size.y
                - 18.0;
            combo = combo.height(if below >= 120.0 {
                height.min(below)
            } else {
                height
            });
        }
        let response = combo.show_ui(ui, |ui| {
            ui.spacing_mut().interact_size.y = self.cell_size[1];
            ui.spacing_mut().button_padding.x = 5.0;
            Grid::new((self.id, "grid"))
                .spacing(vec2(6.0, self.row_gap))
                .show(ui, |ui| {
                    let mut picked = None;
                    for (index, (text, value)) in choices.enumerate() {
                        let button = Button::new(theme::text(text, theme::strong(12.0), ink))
                            .selected(value == current)
                            .corner_radius(6);
                        if ui.add_sized(self.cell_size, button).clicked() {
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
