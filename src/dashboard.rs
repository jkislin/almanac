//! The city page, assembled from the panels in `dashboard/`.

mod date_bar;
mod day_reading;
mod observed;
mod temperature_chart;

use crate::{
    app::Action,
    archive::{DataMode, Units, BASELINE_YEARS, FIRST_YEAR},
    catalog::Place,
    layout,
    map::Atlas,
    selection::Selection,
    theme,
    weather_data::{Status, WeatherData},
};
use chrono::{DateTime, NaiveDate, Utc};
use eframe::egui::{Align, FontSelection, Layout, TextWrapMode, Ui, WidgetText};

/// From this width the page splits into a main column and a side column holding the map.
const TWO_COLUMNS_MIN_WIDTH: f32 = 892.0;
/// Keep the side map proportionate to the compact two-row day card.
const SIDE_MAP_HEIGHT: f32 = 166.0;
const STACKED_MAP_HEIGHT: f32 = 230.0;
/// From this width the date sits beside the city name instead of below it.
const DATE_BESIDE_TITLE_MIN_WIDTH: f32 = 680.0;
/// From this width the city name is set in a larger size.
const LARGE_TITLE_MIN_WIDTH: f32 = 650.0;
const LEAP_DAY_NOTE: &str = "Only leap years have a February 29 instance.";

pub(crate) fn show(
    ui: &mut Ui,
    selection: &Selection,
    units: Units,
    atlas: &mut Atlas,
    mode: DataMode,
    weather: &WeatherData,
    now: DateTime<Utc>,
) -> Option<Action> {
    let place = selection.place();
    let open_city = |picked: Option<&'static Place>| {
        // Clicking the pin of the city already open does nothing.
        picked
            .filter(|other| other.id != place.id)
            .map(Action::OpenPlace)
    };
    title(ui, selection);
    ui.add_space(4.0);

    let station = if mode == DataMode::Real {
        place.station()
    } else {
        None
    };
    let archive = station.map(|station| weather.archive(station));
    let history = match archive {
        Some(Status::Ready { value, .. }) => selection.observed_history(value),
        _ => None,
    };
    let day = if mode == DataMode::Demo {
        selection.demo_day()
    } else {
        history
            .as_ref()
            .map(|history| selection.archive_day(history))
    };
    let date_control = date_bar::show(ui, selection, day.as_ref().map(|day| day.history));
    ui.add_space(10.0);
    let map_pick = reading_and_map(ui, place, atlas, mode, |ui| {
        if let Some((day, instance)) = day
            .as_ref()
            .and_then(|day| day.instance().map(|instance| (day, instance)))
        {
            day_reading::show(ui, day, instance, units, mode);
            if let Some(station) = station {
                ui.add_space(6.0);
                observed::archive_source(ui, station);
                if matches!(
                    archive,
                    Some(Status::Ready {
                        refresh_failed: true,
                        ..
                    })
                ) {
                    ui.label("Showing previously downloaded daily reports.");
                }
            }
        } else if let Some(station) = station.filter(|_| selection.is_today()) {
            observed::current(ui, place, station, units, now, weather.current(station));
        } else {
            let message = match archive {
                Some(Status::Loading) => "Loading NOAA/NCEI daily summaries…",
                Some(Status::Ready { .. }) => {
                    "This station has no complete temperature report for the selected date."
                }
                _ => "Daily station reports are unavailable.",
            };
            observed::daily_notice(ui, "Daily temperatures", message);
        }
    });

    ui.add_space(14.0);
    if let Some(station) = station {
        if selection.is_today() {
            ui.label("The archive shows completed days only. Recent daily reports can take time to appear.");
            ui.add_space(8.0);
        }
        if day.is_none() {
            let message = match archive {
                Some(Status::Loading) => "Loading NOAA/NCEI daily summaries…",
                Some(Status::Ready { .. }) => {
                    "No complete daily temperature reports for this calendar day."
                }
                _ => "The NOAA/NCEI archive is unavailable. The app will try again shortly.",
            };
            observed::daily_notice(ui, "Temperature history", message);
            ui.add_space(6.0);
            observed::archive_source(ui, station);
        }
    }
    let jump_to_chart = matches!(date_control, Some(date_bar::Choice::ShowHistory));
    let archive_refresh_failed = matches!(
        archive,
        Some(Status::Ready {
            refresh_failed: true,
            ..
        })
    );
    let chart_action = day.as_ref().and_then(|day| {
        temperature_chart::show(
            ui,
            day,
            units,
            jump_to_chart,
            station,
            archive_refresh_failed,
        )
    });

    let date_pick = match date_control {
        Some(date_bar::Choice::OpenDate(date)) => Some(date),
        _ => None,
    };
    date_pick
        .map(Action::OpenDate)
        .or(chart_action)
        .or_else(|| open_city(map_pick))
}

/// The selected day's reading and map, side by side or stacked on narrow screens.
fn reading_and_map(
    ui: &mut Ui,
    place: &Place,
    atlas: &mut Atlas,
    mode: DataMode,
    show_reading: impl FnOnce(&mut Ui),
) -> Option<&'static Place> {
    if ui.available_width() >= TWO_COLUMNS_MIN_WIDTH {
        layout::columns(ui, &[0.623, 0.377], 14.0, |columns| {
            show_reading(&mut columns[0]);
            location_panel(&mut columns[1], atlas, place, SIDE_MAP_HEIGHT, mode)
        })
    } else {
        show_reading(ui);
        ui.add_space(12.0);
        location_panel(ui, atlas, place, STACKED_MAP_HEIGHT, mode)
    }
}

fn location_panel(
    ui: &mut Ui,
    atlas: &mut Atlas,
    place: &Place,
    map_height: f32,
    mode: DataMode,
) -> Option<&'static Place> {
    let picked = atlas.card(ui, Some(place), map_height, mode);
    if mode == DataMode::Demo {
        ui.add_space(9.0);
        method_note(ui);
    }
    picked
}

/// The city name with the selected date.
fn title(ui: &mut Ui, selection: &Selection) {
    let width = ui.available_width();
    if width >= DATE_BESIDE_TITLE_MIN_WIDTH {
        layout::columns(ui, &[0.65, 0.35], 10.0, |columns| {
            place_heading(&mut columns[0], selection.place(), width);
            columns[1].add_space(12.0);
            columns[1].with_layout(Layout::top_down(Align::Max), |ui| {
                date_heading(ui, selection.date())
            });
        });
    } else {
        place_heading(ui, selection.place(), width);
        date_heading(ui, selection.date());
    }
}

fn place_heading(ui: &mut Ui, place: &Place, page_width: f32) {
    const AREA_GAP: f32 = 14.0;
    let colors = theme::colors(ui);
    let size = if page_width > LARGE_TITLE_MIN_WIDTH {
        43.0
    } else {
        38.0
    };
    let city = theme::text(place.city, theme::display(size), colors.ink);
    let area = theme::kicker(place.area().to_uppercase(), colors.green);
    let text_width = |text| {
        WidgetText::from(text)
            .into_galley(
                ui,
                Some(TextWrapMode::Extend),
                f32::INFINITY,
                FontSelection::Default,
            )
            .size()
            .x
    };
    if text_width(city.clone()) + AREA_GAP + text_width(area.clone()) <= ui.available_width() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = AREA_GAP;
            ui.label(city);
            ui.label(area);
        });
    } else {
        ui.label(city);
        ui.label(area);
    }
}

fn date_heading(ui: &mut Ui, date: NaiveDate) {
    ui.label(theme::text(
        date.format("%B %-d, %Y").to_string(),
        theme::display(24.0),
        theme::colors(ui).ink,
    ));
}

fn open_date_hint(date: NaiveDate) -> String {
    format!("Open {}", date.format("%B %-d, %Y"))
}

fn method_note(ui: &mut Ui) {
    ui.label(theme::text(
        format!(
            "Demo archive starts in {FIRST_YEAR}. Averages use simulated instances from {}–{}. \
             A single day’s difference from average isn’t evidence of climate change.",
            BASELINE_YEARS.start(),
            BASELINE_YEARS.end()
        ),
        theme::sans(11.5),
        theme::colors(ui).muted,
    ));
}
