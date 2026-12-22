//! Date controls: calendar day, archive year, date shortcuts, and a jump to the chart.

use super::{open_date_hint, temperature_chart::HistoryEntries, LEAP_DAY_NOTE};
use crate::{
    archive::{max_days_in_month, CalendarDay},
    icons::Icon,
    layout,
    selection::Selection,
    theme,
};
use chrono::{Datelike, NaiveDate, TimeDelta};
use eframe::egui::{vec2, Button, ComboBox, Grid, Margin, Ui};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// From this width the controls share one row; narrower, they stack.
const SINGLE_ROW_MIN_WIDTH: f32 = 945.0;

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
    popup_height: Some(288.0),
    columns: 5,
    cell_size: [42.0, 25.0],
    row_gap: 3.0,
};

/// A date control can open an instance or jump to the temperature chart.
pub(super) enum Choice {
    OpenDate(NaiveDate),
    ShowHistory,
}

pub(super) struct Options<'a> {
    pub(super) history: &'a HistoryEntries,
    pub(super) recent_dates: Vec<NaiveDate>,
    pub(super) real: bool,
}

pub(super) fn show(ui: &mut Ui, selection: &Selection, options: Options<'_>) -> Option<Choice> {
    let single_row = ui.available_width() >= SINGLE_ROW_MIN_WIDTH;
    let frame = theme::card(ui).inner_margin(Margin::symmetric(13, 7));
    layout::full_width_frame(ui, frame, |ui| {
        let choice = if single_row {
            ui.horizontal(|ui| controls(ui, selection, &options, single_row))
                .inner
        } else {
            controls(ui, selection, &options, single_row)
        };
        let nearby = options
            .real
            .then(|| neighboring_dates(ui, selection, &options.recent_dates))
            .flatten();
        if CalendarDay::from(selection.date()).is_leap_day() {
            ui.label(theme::text(
                LEAP_DAY_NOTE,
                theme::sans(11.0),
                theme::colors(ui).muted,
            ));
        }
        choice.or(nearby.map(Choice::OpenDate))
    })
    .inner
}

fn controls(
    ui: &mut Ui,
    selection: &Selection,
    options: &Options<'_>,
    single_row: bool,
) -> Option<Choice> {
    let history = options.history;
    let day = calendar_day_row(ui, selection.date(), selection.today());
    let year = year_row(ui, selection, history, options.real);
    if single_row {
        ui.add_space(8.0);
    }
    let shortcut = shortcuts(ui, selection, history);
    let show_history = !history.is_empty()
        && if single_row {
            layout::right_to_left(ui, history_link)
        } else {
            history_link(ui)
        };
    shortcut
        .or(day)
        .or(year)
        .map(Choice::OpenDate)
        .or(show_history.then_some(Choice::ShowHistory))
}

/// Month and day menus. For a day missing in this year, prefer an earlier instance.
fn calendar_day_row(ui: &mut Ui, date: NaiveDate, today: NaiveDate) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        Icon::Calendar.show(ui, vec2(21.0, 28.0), 19.0, colors.green);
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
                current_month,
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

/// The ‹ and › buttons around a drop-down of every year that has an instance.
fn year_row(
    ui: &mut Ui,
    selection: &Selection,
    history: &HistoryEntries,
    include_gaps: bool,
) -> Option<NaiveDate> {
    let year = selection.date().year();
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        ui.label(theme::kicker("YEAR", colors.muted));
        let earlier = date_button(
            ui,
            "‹",
            "Previous available year",
            history.before(year),
            false,
        );
        let calendar_dates = include_gaps
            .then(|| CalendarDay::from(selection.date()).dates_through(selection.today()));
        let observed_dates = history.dates().filter(|_| !include_gaps);
        let upcoming_dates = include_gaps.then(|| {
            let today = selection.today();
            (0..=crate::weather_data::FORECAST_DAYS.num_days())
                .filter_map(move |days| today.checked_add_signed(TimeDelta::days(days)))
                .filter(move |date| {
                    *date > today && CalendarDay::from(*date) == CalendarDay::from(selection.date())
                })
        });
        let picked = YEAR_MENU.show(
            ui,
            year.to_string(),
            upcoming_dates
                .into_iter()
                .flatten()
                .chain(calendar_dates.into_iter().flatten())
                .chain(observed_dates)
                .map(|date| (date.year().to_string(), date)),
            selection.date(),
        );
        let later = date_button(ui, "›", "Next available year", history.after(year), false);
        earlier.or(picked).or(later)
    })
    .inner
}

/// A separate set of day controls; the year arrows still skip unavailable instances.
fn neighboring_dates(
    ui: &mut Ui,
    selection: &Selection,
    recent_dates: &[NaiveDate],
) -> Option<NaiveDate> {
    let today = selection.today();
    let date = selection.date();
    let last_forecast = today
        .checked_add_signed(crate::weather_data::FORECAST_DAYS)
        .unwrap_or(today);
    ui.horizontal_wrapped(|ui| {
        let previous = date_button(
            ui,
            "‹ Day",
            "Previous calendar day",
            date.pred_opt()
                .filter(|date| date.year() >= crate::archive::FIRST_YEAR),
            false,
        );
        let next = date_button(
            ui,
            "Day ›",
            "Next calendar day",
            date.succ_opt().filter(|date| *date <= last_forecast),
            false,
        );
        let yesterday = date_button(
            ui,
            "Yesterday",
            "The previous local date",
            today.pred_opt(),
            today.pred_opt() == Some(date),
        );

        let choices = (0..=crate::weather_data::FORECAST_DAYS.num_days())
            .filter_map(|days| {
                today
                    .checked_add_signed(TimeDelta::days(days))
                    .map(|date| (date, true))
            })
            .chain(recent_dates.iter().rev().copied().map(|date| (date, false)));
        let mut picked = None;
        ComboBox::from_id_salt("nearby-highs-and-lows")
            .selected_text("Recent & upcoming")
            .height(260.0)
            .show_ui(ui, |ui| {
                for (day, forecast) in choices {
                    let suffix = if forecast {
                        " · Forecast*"
                    } else {
                        " · Observed"
                    };
                    let label = format!("{}{suffix}", day.format("%b %-d, %Y"));
                    if ui.selectable_label(date == day, label).clicked() {
                        picked = Some(day);
                        ui.close_menu();
                    }
                }
            });
        previous.or(next).or(yesterday).or(picked)
    })
    .inner
}

/// A button that opens `target`; disabled when there is none.
fn date_button(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    target: Option<NaiveDate>,
    selected: bool,
) -> Option<NaiveDate> {
    let clicked = ui
        .add_enabled_ui(target.is_some(), |ui| theme::chip(ui, label, selected))
        .inner
        .on_hover_text(hint)
        .on_disabled_hover_text(hint)
        .clicked();
    target.filter(|_| clicked)
}

/// "Today", "Last year" and "10 years ago".
fn shortcuts(ui: &mut Ui, selection: &Selection, history: &HistoryEntries) -> Option<NaiveDate> {
    let today = selection.today();
    ui.horizontal(|ui| {
        let to_today = theme::chip(ui, "Today", selection.is_today())
            .on_hover_text("Return to the current day in this city")
            .clicked()
            .then_some(today);
        let last_year = years_back_shortcut(ui, selection, history, "Last year", 1);
        let decade_ago = years_back_shortcut(ui, selection, history, "10 years ago", 10);
        to_today.or(last_year).or(decade_ago)
    })
    .inner
}

/// Opens the same calendar day `years_back` years before the current local year.
fn years_back_shortcut(
    ui: &mut Ui,
    selection: &Selection,
    history: &HistoryEntries,
    label: &str,
    years_back: i32,
) -> Option<NaiveDate> {
    let target_year = selection.today().year() - years_back;
    let target = history.dates().find(|date| date.year() == target_year);
    let hint = match target {
        Some(date) => open_date_hint(date),
        None => format!(
            "No {} instance in {target_year}",
            CalendarDay::from(selection.date()).short_label()
        ),
    };
    date_button(ui, label, &hint, target, target == Some(selection.date()))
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
    ) -> Option<T> {
        let ink = theme::colors(ui).ink;
        let mut combo = ComboBox::from_id_salt(self.id)
            .width(self.button_width)
            .selected_text(theme::text(label, theme::strong(13.0), ink));
        if let Some(height) = self.popup_height {
            combo = combo.height(height);
        }
        combo
            .show_ui(ui, |ui| {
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
                            }
                            if (index + 1) % self.columns == 0 {
                                ui.end_row();
                            }
                        }
                        picked
                    })
                    .inner
            })
            .inner
            .flatten()
    }
}
