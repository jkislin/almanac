//! The city page, assembled from the panels in `dashboard/`.

mod date_bar;
mod day_reading;
mod observed;
mod temperature_chart;

use crate::{
    app::Action,
    archive::{DailySource, DataMode, Units, BASELINE_YEARS, FIRST_YEAR},
    catalog::Place,
    layout,
    map::Atlas,
    selection::Selection,
    theme,
    weather_data::{DailyReports, Status, WeatherData},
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
    weather: WeatherView<'_>,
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

    let WeatherView {
        mode,
        source,
        data,
        now,
    } = weather;
    let station = if mode == DataMode::Real {
        place.station()
    } else {
        None
    };
    let archive = station.map_or(Status::Unavailable, |station| data.archive(station));
    let recent = station.map_or(Status::Unavailable, |station| data.recent(station));
    let reports = DailyReports {
        noaa: archive.value(),
        acis: recent.value(),
    };
    let history = station.and_then(|_| selection.observed_history(reports));
    let day = if mode == DataMode::Demo {
        selection.demo_day()
    } else {
        history
            .as_ref()
            .map(|history| selection.archive_day(history, reports))
    };
    let forecast = if selection.date() >= selection.today() {
        station.map_or(Status::Unavailable, |station| data.forecast(station))
    } else {
        Status::Unavailable
    };
    let archived_forecast =
        if selection.date() < selection.today() && reports.observed(selection.date()).is_none() {
            station.map_or(Status::Unavailable, |station| {
                data.archived_forecast(station, selection.date())
            })
        } else {
            Status::Unavailable
        };
    let forecast_day = forecast
        .value()
        .and_then(|forecast| forecast.day(selection.date(), selection.today()));
    let sources = observed::DaySources::new(
        selection.date(),
        selection.today(),
        reports,
        forecast_day,
        archived_forecast.value(),
    );
    let recent_dates = std::iter::successors(selection.today().pred_opt(), |date| date.pred_opt())
        .take(30)
        .filter(|date| reports.observed(*date).is_some())
        .collect();
    let date_control = date_bar::show(
        ui,
        selection,
        date_bar::Options {
            history: day.as_ref().map(|day| day.history),
            real: station.is_some(),
            recent_dates,
        },
    );
    ui.add_space(10.0);
    let (map_pick, source_pick) = reading_and_map(
        ui,
        place,
        atlas,
        mode,
        |ui| {
            let Some(station) = station else {
                if let Some((day, instance)) = day
                    .as_ref()
                    .and_then(|day| day.instance().map(|instance| (day, instance)))
                {
                    day_reading::show(
                        ui,
                        Some(day),
                        day_reading::Reading::observed(instance.weather, DailySource::Automatic),
                        units,
                        mode,
                        selection.is_today(),
                    );
                }
                return None;
            };
            let picked = observed::source_picker(ui, &sources, source);
            let daily = sources.choose(picked.unwrap_or(source));
            if let Some(reading) = daily.map(observed::DailyReading::temperatures) {
                day_reading::show(ui, day.as_ref(), reading, units, mode, selection.is_today());
            }
            match daily {
                Some(observed::DailyReading::Observed { source, .. }) => {
                    ui.add_space(6.0);
                    match source {
                        DailySource::Noaa => observed::archive_source(ui, station),
                        DailySource::Acis => observed::preliminary_source(ui, station),
                        _ => unreachable!("an observation has a recorded source"),
                    }
                    if (source == DailySource::Noaa && archive.refresh_failed())
                        || (source == DailySource::Acis && recent.refresh_failed())
                    {
                        ui.label("Showing previously downloaded daily reports.");
                    }
                }
                Some(observed::DailyReading::Forecast(_)) => {
                    if let Some(value) = forecast.value() {
                        ui.add_space(6.0);
                        observed::forecast_source(ui, place, station, value);
                        if forecast.refresh_failed() {
                            ui.label("Couldn’t refresh; showing the previous forecast.");
                        }
                    }
                }
                Some(observed::DailyReading::ArchivedForecast(forecast)) => {
                    ui.add_space(6.0);
                    observed::archived_forecast_source(ui, place, station, forecast);
                }
                None if selection.is_future() => {
                    let message = match forecast {
                        Status::Loading => "Loading the NWS forecast…",
                        _ => "No NWS forecast available for this date.",
                    };
                    observed::daily_notice(ui, "NWS forecast", message);
                }
                None if !selection.is_today() => {
                    let message = if matches!(archive, Status::Loading)
                        || matches!(recent, Status::Loading)
                    {
                        "Looking for daily station reports…"
                    } else if matches!(archived_forecast, Status::Loading) {
                        "No observation found. Looking up an archived forecast…"
                    } else if archive.value().is_none() && recent.value().is_none() {
                        "Daily station reports are unavailable."
                    } else {
                        "This station has no complete temperature report for the selected date."
                    };
                    observed::daily_notice(ui, "Daily temperatures", message);
                }
                None => {
                    day_reading::show(
                        ui,
                        day.as_ref(),
                        day_reading::Reading::missing(),
                        units,
                        mode,
                        true,
                    );
                    ui.add_space(6.0);
                    let message = if matches!(forecast, Status::Loading) {
                        "Loading the NWS forecast…"
                    } else {
                        "The NWS forecast is unavailable."
                    };
                    ui.label(message);
                }
            }
            picked.map(Action::SetDailySource)
        },
        |ui| {
            if let Some(station) = station.filter(|_| selection.is_today()) {
                ui.add_space(9.0);
                observed::current(ui, place, station, units, now, data.current(station));
            }
        },
    );

    ui.add_space(14.0);
    if let Some(station) = station {
        if day.is_none() {
            let message = if matches!(archive, Status::Loading) || matches!(recent, Status::Loading)
            {
                "Loading recorded daily history…"
            } else if archive.value().is_none() && recent.value().is_none() {
                "The daily archive is unavailable. The app will try again shortly."
            } else {
                "No complete daily temperature reports for this calendar day."
            };
            observed::daily_notice(ui, "Temperature history", message);
            ui.add_space(6.0);
            observed::archive_source(ui, station);
        }
    }
    let jump_to_chart = matches!(date_control, Some(date_bar::Choice::ShowHistory));
    let archive_refresh_failed = archive.refresh_failed() || recent.refresh_failed();
    let chart_action = day.as_ref().and_then(|day| {
        let omitted_forecast = day.instance().is_none() && sources.has_standalone_reading();
        let credits = temperature_chart::HistoryCredits {
            station,
            refresh_failed: archive_refresh_failed,
            omitted_forecast,
        };
        temperature_chart::show(ui, day, units, jump_to_chart, credits)
    });

    let date_pick = match date_control {
        Some(date_bar::Choice::OpenDate(date)) => Some(date),
        _ => None,
    };
    date_pick
        .map(Action::OpenDate)
        .or(source_pick)
        .or(chart_action)
        .or_else(|| open_city(map_pick))
}

pub(crate) struct WeatherView<'a> {
    pub(crate) mode: DataMode,
    pub(crate) source: DailySource,
    pub(crate) data: &'a WeatherData,
    pub(crate) now: DateTime<Utc>,
}

/// The selected day's reading and map, side by side or stacked on narrow screens.
fn reading_and_map(
    ui: &mut Ui,
    place: &Place,
    atlas: &mut Atlas,
    mode: DataMode,
    show_reading: impl FnOnce(&mut Ui) -> Option<Action>,
    below_map: impl FnOnce(&mut Ui),
) -> (Option<&'static Place>, Option<Action>) {
    if ui.available_width() >= TWO_COLUMNS_MIN_WIDTH {
        layout::columns(ui, &[0.623, 0.377], 14.0, |columns| {
            let action = show_reading(&mut columns[0]);
            let map = location_panel(&mut columns[1], atlas, place, SIDE_MAP_HEIGHT, mode);
            below_map(&mut columns[1]);
            (map, action)
        })
    } else {
        let action = show_reading(ui);
        ui.add_space(12.0);
        let map = location_panel(ui, atlas, place, STACKED_MAP_HEIGHT, mode);
        below_map(ui);
        (map, action)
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
