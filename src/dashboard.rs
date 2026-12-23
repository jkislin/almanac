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
    weather_data::{DailyReading, DailySource, Reading, StationWeather, Status},
};
use chrono::{DateTime, NaiveDate, Utc};
use eframe::egui::{Align, FontSelection, Layout, Rect, TextWrapMode, Ui, WidgetText};
use temperature_chart::HistoryEntries;
pub(crate) use temperature_chart::{Overlay, Overlays};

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
    title(ui, selection);
    ui.add_space(4.0);

    let place = selection.place();
    let demo = if weather.mode == DataMode::Demo {
        selection.demo_history()
    } else {
        None
    };
    let (display, observed) = if let Some(station) = &weather.station {
        HistoryEntries::real(selection, station)
    } else {
        (HistoryEntries::demo(selection.date(), demo), None)
    };
    let history = observed.as_ref().or(demo);
    let date_pick = date_bar::show(ui, selection, weather.mode);
    ui.add_space(10.0);
    let (map_pick, source_pick) = reading_and_map(ui, place, atlas, weather.mode, |ui| {
        let view = day_reading::View {
            history,
            units,
            mode: weather.mode,
            is_today: selection.is_today(),
            history_loading: weather
                .station
                .as_ref()
                .is_some_and(StationWeather::history_loading),
        };
        if let Some(day) = &weather.station {
            show_station_day(ui, selection, view, weather.source, weather.now, day)
        } else {
            let reading = history
                .and_then(|history| history.in_year(selection.year()))
                .map_or_else(Reading::default, |instance| {
                    Reading::observed(instance.weather, DailySource::Automatic)
                });
            (day_reading::show(ui, view, reading, |_| {}), None)
        }
    });

    ui.add_space(14.0);
    let chart_action = if display.is_empty() {
        if let Some(day) = &weather.station {
            let message = if day.history_loading() {
                "Loading recorded daily history…"
            } else if !day.has_history() {
                "The daily archive is unavailable. The app will try again shortly."
            } else {
                "No complete daily temperature reports for this calendar day."
            };
            observed::daily_notice(ui, "Temperature history", message);
            ui.add_space(6.0);
            observed::archive_source(ui, day.station);
        }
        None
    } else {
        let credits = temperature_chart::HistoryCredits {
            station: weather.station.as_ref().map(|day| day.station),
            refresh_failed: weather
                .station
                .as_ref()
                .is_some_and(StationWeather::history_refresh_failed),
        };
        temperature_chart::show(ui, &display, history, units, weather.overlays, credits)
    };

    date_pick
        .map(Action::OpenDate)
        .or(source_pick)
        .or(chart_action)
        // Clicking the pin of the city already open does nothing.
        .or_else(|| {
            map_pick
                .filter(|other| other.id != place.id)
                .map(Action::OpenPlace)
        })
}

pub(crate) struct WeatherView<'a> {
    pub(crate) mode: DataMode,
    pub(crate) source: DailySource,
    pub(crate) station: Option<StationWeather<'a>>,
    pub(crate) now: DateTime<Utc>,
    pub(crate) overlays: Overlays,
}

fn show_station_day(
    ui: &mut Ui,
    selection: &Selection,
    view: day_reading::View<'_>,
    source: DailySource,
    now: DateTime<Utc>,
    weather: &StationWeather<'_>,
) -> (Rect, Option<Action>) {
    let station = weather.station;
    let units = view.units;
    let date = selection.date();
    let sources = weather.readings(date).map(|(source, _)| source);
    let picked = observed::source_picker(ui, sources, source);
    let daily = weather.choose(date, picked.unwrap_or(source));
    let reading = daily.map_or_else(Reading::default, DailyReading::temperatures);
    let frame = day_reading::show(ui, view, reading, |ui| {
        if selection.is_today() {
            observed::current(
                ui,
                selection.place(),
                station,
                units,
                now,
                weather.current(),
            );
        }
    });
    ui.add_space(6.0);
    match daily {
        Some(DailyReading::Observed { source, .. }) => {
            match source {
                DailySource::Noaa => observed::archive_source(ui, station),
                DailySource::Acis => observed::preliminary_source(ui, station),
                _ => unreachable!("an observation has a recorded source"),
            }
            if (source == DailySource::Noaa && weather.archive().refresh_failed())
                || (source == DailySource::Acis && weather.recent().refresh_failed())
            {
                ui.label("Showing previously downloaded daily reports.");
            }
        }
        Some(DailyReading::Forecast(value)) => {
            observed::forecast_source(ui, selection.place(), station, value);
            if weather.forecast(date).refresh_failed() {
                ui.label("Couldn’t refresh; showing the previous forecast.");
            }
        }
        Some(DailyReading::ArchivedForecast(value)) => {
            observed::archived_forecast_source(ui, selection.place(), station, value);
        }
        None => {
            let message = if date >= selection.today() {
                if matches!(weather.forecast(date), Status::Loading) {
                    "Loading the NWS forecast…"
                } else {
                    "The NWS forecast is unavailable."
                }
            } else if weather.history_loading() {
                "Looking for daily station reports…"
            } else if matches!(weather.archived_forecast(date), Status::Loading) {
                "No observation found. Looking up an archived forecast…"
            } else if !weather.has_history() {
                "Daily station reports are unavailable."
            } else {
                "This station has no complete temperature report for the selected date."
            };
            ui.label(message);
        }
    }
    (frame, picked.map(Action::SetDailySource))
}

/// The selected day's reading and map, side by side or stacked on narrow screens.
fn reading_and_map(
    ui: &mut Ui,
    place: &Place,
    atlas: &mut Atlas,
    mode: DataMode,
    show_reading: impl FnOnce(&mut Ui) -> (Rect, Option<Action>),
) -> (Option<&'static Place>, Option<Action>) {
    if ui.available_width() >= TWO_COLUMNS_MIN_WIDTH {
        layout::columns(ui, [0.623, 0.377], 14.0, |[reading, atlas_column]| {
            let (frame, action) = show_reading(reading);
            let map = match mode {
                DataMode::Real => {
                    let top_gap = frame.top() - atlas_column.cursor().top();
                    if top_gap > 0.0 {
                        atlas_column.add_space(top_gap);
                    }
                    atlas.matching_city_card(atlas_column, place, frame.height(), mode)
                }
                DataMode::Demo => location_panel(atlas_column, atlas, place, SIDE_MAP_HEIGHT, mode),
            };
            (map, action)
        })
    } else {
        let (_, action) = show_reading(ui);
        ui.add_space(12.0);
        let map = location_panel(ui, atlas, place, STACKED_MAP_HEIGHT, mode);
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
        layout::columns(ui, [0.65, 0.35], 10.0, |[city, date]| {
            place_heading(city, selection.place(), width);
            date.add_space(12.0);
            date.with_layout(Layout::top_down(Align::Max), |ui| {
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
