//! The card of date controls: choose a calendar day and year, jump to a shortcut, or open the history chart.

use crate::{
    archive::{max_days_in_month, CalendarDay},
    icons::Icon,
    selection::Selection,
    theme,
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{vec2, Align, Button, ComboBox, Grid, Layout, Margin, Sense, Ui};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// From this width the controls share one row; narrower, they stack.
const SINGLE_ROW_MIN_WIDTH: f32 = 945.0;

const MONTH_MENU: GridMenu = GridMenu {
    id: "calendar-month",
    width: 60.0,
    list_height: None,
    columns: 4,
    cell: [40.0, 28.0],
    row_gap: 4.0,
};
const DAY_MENU: GridMenu = GridMenu {
    id: "calendar-day",
    width: 48.0,
    list_height: None,
    columns: 7,
    cell: [26.0, 28.0],
    row_gap: 4.0,
};
const YEAR_MENU: GridMenu = GridMenu {
    id: "archive-year",
    width: 72.0,
    list_height: Some(288.0),
    columns: 5,
    cell: [42.0, 25.0],
    row_gap: 3.0,
};

/// What the user clicked this frame.
pub struct Clicks {
    /// An edition to open.
    pub open_date: Option<NaiveDate>,
    /// The "Temperature history" link.
    pub show_history: bool,
}

pub fn show(ui: &mut Ui, selection: &Selection) -> Clicks {
    let width = ui.available_width();
    theme::card(ui)
        .inner_margin(Margin::symmetric(13, 7))
        .show(ui, |ui| {
            ui.set_width(width - 28.0);
            let clicks = if width >= SINGLE_ROW_MIN_WIDTH {
                ui.horizontal(|ui| {
                    let picked = day_and_year_pickers(ui, selection);
                    ui.add_space(8.0);
                    let shortcut = shortcuts(ui, selection);
                    let show_history = ui
                        .with_layout(Layout::right_to_left(Align::Center), history_link)
                        .inner;
                    Clicks {
                        open_date: shortcut.or(picked),
                        show_history,
                    }
                })
                .inner
            } else {
                let picked = day_and_year_pickers(ui, selection);
                let shortcut = shortcuts(ui, selection);
                Clicks {
                    open_date: shortcut.or(picked),
                    show_history: history_link(ui),
                }
            };
            let date = selection.date();
            if date.month() == 2 && date.day() == 29 {
                ui.label(theme::text(
                    "Only leap years have a February 29 edition.",
                    theme::sans(11.0),
                    theme::colors(ui).muted,
                ));
            }
            clicks
        })
        .inner
}

fn day_and_year_pickers(ui: &mut Ui, selection: &Selection) -> Option<NaiveDate> {
    let day = calendar_day_row(ui, selection.date(), selection.today);
    let year = year_row(ui, selection);
    day.or(year)
}

/// Month and day drop-downs. Picking a day that doesn't exist in the selected year opens its nearest earlier edition.
fn calendar_day_row(ui: &mut Ui, date: NaiveDate, today: NaiveDate) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        let (icon, _) = ui.allocate_exact_size(vec2(21.0, 28.0), Sense::hover());
        Icon::Calendar.paint(ui.painter(), icon.center(), 19.0, colors.green);
        ui.label(theme::kicker("CALENDAR DAY", colors.muted));

        let current_month = date.month();
        let month = MONTH_MENU
            .show(
                ui,
                MONTHS[current_month as usize - 1].to_owned(),
                MONTHS
                    .iter()
                    .zip(1_u32..)
                    .map(|(name, number)| ((*name).to_owned(), number)),
                |number| number == current_month,
            )
            .unwrap_or(current_month);

        // A month change can leave the day too large (Jan 31 → Feb).
        let current_day = date.day().min(max_days_in_month(month));
        let day = DAY_MENU
            .show(
                ui,
                current_day.to_string(),
                (1..=max_days_in_month(month)).map(|day| (day.to_string(), day)),
                |day| day == current_day,
            )
            .unwrap_or(current_day);

        if (month, day) == (date.month(), date.day()) {
            None
        } else {
            CalendarDay::new(month, day)?.resolve(date.year(), today)
        }
    })
    .inner
}

/// The ‹ and › buttons around a drop-down of every year that has an edition.
fn year_row(ui: &mut Ui, selection: &Selection) -> Option<NaiveDate> {
    let history = &selection.history;
    let year = selection.date().year();
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        ui.label(theme::kicker("YEAR", colors.muted));
        let earlier = step_button(
            ui,
            "‹",
            "Previous available year",
            history.edition_before(year),
        );
        let picked = YEAR_MENU.show(
            ui,
            year.to_string(),
            history
                .editions
                .iter()
                .map(|edition| (edition.date.year().to_string(), edition.date)),
            |date| date.year() == year,
        );
        let later = step_button(ui, "›", "Next available year", history.edition_after(year));
        earlier.or(picked).or(later)
    })
    .inner
}

/// A button that opens `target`; disabled when there is none.
fn step_button(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    target: Option<NaiveDate>,
) -> Option<NaiveDate> {
    let clicked = ui
        .add_enabled_ui(target.is_some(), |ui| theme::chip(ui, label, false))
        .inner
        .on_hover_text(hint)
        .on_disabled_hover_text(hint)
        .clicked();
    target.filter(|_| clicked)
}

/// "Today", "Last year" and "10 years ago".
fn shortcuts(ui: &mut Ui, selection: &Selection) -> Option<NaiveDate> {
    let today = selection.today;
    ui.horizontal(|ui| {
        let to_today = theme::chip(ui, "Today", selection.date() == today)
            .on_hover_text("Return to the current day in this city")
            .clicked()
            .then_some(today);
        let last_year = years_back_shortcut(ui, selection, "Last year", 1);
        let decade_ago = years_back_shortcut(ui, selection, "10 years ago", 10);
        to_today.or(last_year).or(decade_ago)
    })
    .inner
}

/// Opens the selected calendar day as it was `years_back` years before this year, if the archive has it.
fn years_back_shortcut(
    ui: &mut Ui,
    selection: &Selection,
    label: &str,
    years_back: i32,
) -> Option<NaiveDate> {
    let target_year = selection.today.year() - years_back;
    let target = selection
        .history
        .in_year(target_year)
        .map(|edition| edition.date);
    let response = ui
        .add_enabled_ui(target.is_some(), |ui| {
            theme::chip(ui, label, target == Some(selection.date()))
        })
        .inner;
    let hint = match target {
        Some(date) => format!("Open {}", date.format("%B %-d, %Y")),
        None => format!(
            "No {} edition in {target_year}",
            CalendarDay::from(selection.date()).short_label()
        ),
    };
    let clicked = response
        .on_hover_text(&hint)
        .on_disabled_hover_text(hint)
        .clicked();
    target.filter(|_| clicked)
}

fn history_link(ui: &mut Ui) -> bool {
    theme::chip(ui, "Temperature history ↓", false)
        .on_hover_text("See daily highs and lows for every available year")
        .clicked()
}

/// A drop-down whose choices are laid out as a grid of small buttons.
struct GridMenu {
    id: &'static str,
    /// Width of the closed drop-down.
    width: f32,
    /// Height of the open list; `None` uses egui's default.
    list_height: Option<f32>,
    columns: usize,
    /// Size of each choice's button.
    cell: [f32; 2],
    row_gap: f32,
}

impl GridMenu {
    /// Shows the drop-down labeled `label`. Returns the choice clicked this frame, if any.
    fn show<T: Copy>(
        &self,
        ui: &mut Ui,
        label: String,
        choices: impl Iterator<Item = (String, T)>,
        is_current: impl Fn(T) -> bool,
    ) -> Option<T> {
        let mut picked = None;
        let ink = theme::colors(ui).ink;
        let mut combo = ComboBox::from_id_salt(self.id)
            .width(self.width)
            .selected_text(theme::text(label, theme::strong(13.0), ink));
        if let Some(height) = self.list_height {
            combo = combo.height(height);
        }
        combo.show_ui(ui, |ui| {
            ui.spacing_mut().interact_size.y = self.cell[1];
            ui.spacing_mut().button_padding.x = 5.0;
            Grid::new((self.id, "grid"))
                .spacing(vec2(6.0, self.row_gap))
                .show(ui, |ui| {
                    for (index, (text, value)) in choices.enumerate() {
                        if grid_button(ui, text, self.cell, is_current(value)) {
                            picked = Some(value);
                        }
                        if (index + 1) % self.columns == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
        picked
    }
}

fn grid_button(ui: &mut Ui, text: String, size: [f32; 2], selected: bool) -> bool {
    let ink = theme::colors(ui).ink;
    let button = Button::new(theme::text(text, theme::strong(12.0), ink))
        .selected(selected)
        .corner_radius(6);
    ui.add_sized(size, button).clicked()
}
