//! The city page, assembled from the panels in `dashboard/`.

mod date_bar;
mod observed;
mod reading_card;
mod temperature_chart;

use crate::{
    app::Action,
    archive::{Baseline, BaselinePeriod, Resolution, TemperatureHistory, TemperatureKind, Units},
    catalog::Place,
    layout,
    map::Atlas,
    selection::Selection,
    theme,
    weather_data::{
        Availability, CoveredPeriods, DailyReading, DailySource, OlderStatus, Reading,
        StationWeather, Status,
    },
};
use chrono::{DateTime, Utc};
use eframe::egui::{
    vec2, Align, FontSelection, Layout, Rect, Separator, TextWrapMode, Ui, WidgetInfo, WidgetText,
    WidgetType,
};
use temperature_chart::HistoryEntries;
pub(crate) use temperature_chart::{ChartLayer, ChartOptions};

impl Resolution {
    fn adjective(self) -> &'static str {
        match self {
            Self::Day => "Daily",
            Self::Week => "Weekly",
            Self::Month => "Monthly",
            Self::Season => "Seasonal",
        }
    }

    fn period_name(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Season => "season",
        }
    }

    fn history_title(self) -> &'static str {
        match self {
            Self::Day => "Temperature history",
            Self::Week => "Weekly temperature history",
            Self::Month => "Monthly temperature history",
            Self::Season => "Seasonal temperature history",
        }
    }

    fn comparison_title(self, is_today: bool) -> &'static str {
        match self {
            Self::Day if is_today => "Today vs average",
            Self::Day => "This day vs average",
            Self::Week => "Week vs average",
            Self::Month => "Month vs average",
            Self::Season => "Season vs average",
        }
    }

    fn temperature_label(self, reading: Reading, kind: TemperatureKind) -> &'static str {
        match (self, kind) {
            (Self::Day, _) => reading.temperature_label(kind),
            (_, TemperatureKind::High) => "Avg. high",
            (_, TemperatureKind::Midpoint) => "Avg. midpoint",
            (_, TemperatureKind::Low) => "Avg. low",
        }
    }
}

/// From this width the page splits into a main column and a side column holding the map.
const TWO_COLUMNS_MIN_WIDTH: f32 = 892.0;
const STACKED_MAP_HEIGHT: f32 = 230.0;
/// From this width the date sits beside the city name instead of below it.
const DATE_BESIDE_TITLE_MIN_WIDTH: f32 = 780.0;
/// Leave space for the year grid to open below its control without hitting the window edge.
const DATE_COLUMN_WIDTH: f32 = 430.0;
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
    let station = &weather.station;
    let resolution = selection.resolution();
    let covered = resolution
        .requires_coverage_to_date()
        .then(|| station.covered_periods(resolution));
    let header_action = title(
        ui,
        selection,
        weather.comparison_period,
        station.older_status(),
        covered.as_ref(),
    );
    ui.add_space(10.0);

    if covered
        .as_ref()
        .is_some_and(|covered| !covered.includes(selection.period()))
    {
        let message = if station.history_loading() {
            "Loading daily observations…"
        } else {
            "No period has enough daily observations to calculate an average."
        };
        observed::history_notice(ui, resolution.history_title(), message);
        return header_action;
    }

    let (display, observed) = HistoryEntries::from_station(selection, station);
    let history = HistoryView::new(observed.as_ref(), weather.comparison_period, station);
    let (map_pick, source_pick) = reading_and_map(ui, place, atlas, |ui| {
        let view = reading_card::View {
            history,
            units,
            resolution,
            title: resolution.comparison_title(selection.is_today()),
            history_loading: station.history_loading(),
        };
        match resolution {
            Resolution::Day => {
                show_station_day(ui, selection, view, weather.source, weather.now, station)
            }
            _ => (show_station_period(ui, selection, view, station), None),
        }
    });

    ui.add_space(14.0);
    let chart_action = if display.is_empty() {
        let message = if station.history_loading() {
            "Loading recorded daily history…".to_owned()
        } else if !station.has_history() {
            "The daily archive is unavailable. The app will try again shortly.".to_owned()
        } else if resolution == Resolution::Day {
            "No complete daily temperature reports for this calendar day.".to_owned()
        } else {
            format!(
                "No finished {}s with enough observations for {}.",
                resolution.period_name(),
                display.period_label()
            )
        };
        observed::history_notice(ui, resolution.history_title(), &message);
        ui.add_space(6.0);
        if station.uses_area(selection.date()) {
            observed::area_source(ui, None);
        } else {
            observed::archive_source(ui, station.station);
        }
        None
    } else {
        temperature_chart::show(ui, &display, history, units, weather.chart_options, station)
    };

    header_action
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
    pub(crate) source: DailySource,
    pub(crate) station: StationWeather<'a>,
    pub(crate) now: DateTime<Utc>,
    pub(crate) comparison_period: BaselinePeriod,
    pub(crate) chart_options: ChartOptions,
}

#[derive(Clone, Copy)]
struct HistoryView<'a> {
    archive: Option<&'a TemperatureHistory>,
    comparison_period: BaselinePeriod,
    older_status: OlderStatus,
    area_ready: bool,
    station_archive_ready: bool,
}

impl<'a> HistoryView<'a> {
    fn new(
        archive: Option<&'a TemperatureHistory>,
        comparison_period: BaselinePeriod,
        station: &StationWeather<'_>,
    ) -> Self {
        Self {
            archive,
            comparison_period,
            older_status: station.older_status(),
            area_ready: station.station.threadex.is_none()
                || station.area_availability() == Availability::Available,
            station_archive_ready: station.archive().value().is_some(),
        }
    }

    fn baseline(self, period: BaselinePeriod) -> Option<Baseline> {
        if period.needs_older_archive() && !self.older_status.checked() {
            return None;
        }
        // Don't label an older-only or airport-only sample as the custom window while a feed
        // for the rest of that window is missing. A checked archive may still have gaps.
        if period == BaselinePeriod::Custom && !(self.station_archive_ready && self.area_ready) {
            return None;
        }
        self.archive
            .and_then(|archive| archive.baseline_for(period))
    }

    fn comparison(self) -> Option<Baseline> {
        self.baseline(self.comparison_period)
    }
}

fn show_station_day(
    ui: &mut Ui,
    selection: &Selection,
    view: reading_card::View<'_>,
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
    let frame = reading_card::show(ui, view, reading, reading.marked(), |ui| {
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
        Some(DailyReading::Area(report)) => {
            observed::area_source(ui, Some(report));
            if weather.area_refresh_failed() {
                ui.label("Showing previously downloaded area reports.");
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
            } else if weather.uses_area(date) {
                match weather.area_availability() {
                    Availability::Loading => "Loading Saranac Lake Area reports…",
                    Availability::Unavailable => "Saranac Lake Area reports are unavailable.",
                    Availability::Available => {
                        "No complete Saranac Lake Area report for this date."
                    }
                }
            } else if weather.station_history_loading() {
                "Looking for daily station reports…"
            } else if matches!(weather.archived_forecast(date), Status::Loading) {
                "No observation found. Looking up an archived forecast…"
            } else if !weather.has_station_history() {
                "Daily station reports are unavailable."
            } else {
                "This station has no complete temperature report for the selected date."
            };
            ui.label(message);
            if weather.uses_area(date) {
                observed::area_source(ui, None);
            }
        }
    }
    (frame, picked.map(Action::SetDailySource))
}

fn show_station_period(
    ui: &mut Ui,
    selection: &Selection,
    view: reading_card::View<'_>,
    weather: &StationWeather<'_>,
) -> Rect {
    let resolution = selection.resolution();
    let period = weather.observed_period(selection.period());
    let average = period.average;
    let values = average.weather(resolution);
    let reading = values.map_or_else(Reading::default, Reading::from_period);
    let frame = reading_card::show(ui, view, reading, period.sources.acis, |ui| {
        ui.add_space(8.0);
        let coverage = format!(
            "{}/{} days observed",
            average.observed_days, average.total_days
        );
        let text = if average.finished {
            coverage
        } else {
            format!("{} to date · {coverage}", resolution.label())
        };
        let response = ui.label(theme::text(text, theme::sans(11.5), theme::ON_FOREST_MUTED));
        if !average.finished {
            response.on_hover_text("Only completed local days. This period is not yet included in the chart, records, or baselines.");
        }
    });
    ui.add_space(6.0);
    if values.is_none() {
        if weather.history_loading() {
            ui.label("Looking for daily station reports…");
        } else if average.finished {
            ui.label(format!(
                "Not enough observations to average this {} (at least {} days needed).",
                resolution.period_name(),
                average.minimum_days()
            ));
        } else {
            ui.label(format!(
                "No completed days with observations yet this {}.",
                resolution.period_name()
            ));
        }
    }
    let station = weather.station;
    if period.sources.noaa {
        observed::archive_source(ui, station);
        if weather.archive().refresh_failed() {
            ui.label("Showing previously downloaded daily reports.");
        }
    }
    if period.sources.acis {
        observed::preliminary_source(ui, station);
    }
    if period.sources.area {
        observed::area_source(ui, None);
    }
    frame
}

/// The comparison card and map, side by side or stacked on narrow screens.
fn reading_and_map(
    ui: &mut Ui,
    place: &Place,
    atlas: &mut Atlas,
    show_reading: impl FnOnce(&mut Ui) -> (Rect, Option<Action>),
) -> (Option<&'static Place>, Option<Action>) {
    if ui.available_width() >= TWO_COLUMNS_MIN_WIDTH {
        layout::columns(ui, [0.623, 0.377], 14.0, |[reading, atlas_column]| {
            let (frame, action) = show_reading(reading);
            let top_gap = frame.top() - atlas_column.cursor().top();
            if top_gap > 0.0 {
                atlas_column.add_space(top_gap);
            }
            let map = atlas.fitted_card(atlas_column, Some(place), frame.height());
            (map, action)
        })
    } else {
        let (_, action) = show_reading(ui);
        ui.add_space(12.0);
        let map = atlas.card(ui, Some(place), STACKED_MAP_HEIGHT);
        (map, action)
    }
}

/// Keep the date controls with the date heading, beside the city name when there's room.
fn title(
    ui: &mut Ui,
    selection: &Selection,
    period: BaselinePeriod,
    older_status: OlderStatus,
    covered: Option<&CoveredPeriods<'_>>,
) -> Option<Action> {
    let width = ui.available_width();
    let date_controls = |ui: &mut Ui| date_bar::show(ui, selection, covered).map(Action::OpenDate);
    if width >= DATE_BESIDE_TITLE_MIN_WIDTH {
        const GAP: f32 = 10.0;
        let date_fraction = DATE_COLUMN_WIDTH / (width - GAP);
        layout::columns(
            ui,
            [1.0 - date_fraction, date_fraction],
            GAP,
            |[city, date]| {
                place_heading(city, selection.place(), width);
                let view = resolution_controls(city, selection.resolution());
                let comparison = comparison_controls(city, period, older_status);
                date_controls(date).or(view).or(comparison)
            },
        )
    } else {
        place_heading(ui, selection.place(), width);
        let view = resolution_controls(ui, selection.resolution());
        let date = date_controls(ui);
        ui.add_space(4.0);
        let comparison = comparison_controls(ui, period, older_status);
        date.or(view).or(comparison)
    }
}

fn older_archive_note(status: OlderStatus) -> Option<&'static str> {
    match status {
        OlderStatus::NotRequested => {
            Some("1931–1960 records haven’t been requested for this city.")
        }
        OlderStatus::Queued => Some("1931–1960 records queued…"),
        OlderStatus::Loading => Some("Loading 1931–1960 records…"),
        OlderStatus::Empty => Some("No 1931–1960 records for this site."),
        OlderStatus::Failed => Some("Couldn’t load 1931–1960 records."),
        OlderStatus::Loaded => None,
    }
}

fn resolution_controls(ui: &mut Ui, current: Resolution) -> Option<Action> {
    ui.horizontal_wrapped(|ui| {
        let mut action = None;
        for resolution in Resolution::ALL {
            let selected = resolution == current;
            let response = theme::chip(ui, resolution.label(), selected);
            response.widget_info(|| {
                WidgetInfo::selected(
                    WidgetType::SelectableLabel,
                    true,
                    selected,
                    resolution.label(),
                )
            });
            if response.clicked() && !selected {
                action = Some(Action::SetResolution(resolution));
            }
        }
        action
    })
    .inner
}

fn comparison_controls(
    ui: &mut Ui,
    current: BaselinePeriod,
    older_status: OlderStatus,
) -> Option<Action> {
    let comparison = ui
        .horizontal_wrapped(|ui| {
            ui.label(theme::text(
                "Compare to:",
                theme::strong(12.0),
                theme::colors(ui).muted,
            ));
            let mut action = None;
            for period in [
                BaselinePeriod::Early,
                BaselinePeriod::WmoReference,
                BaselinePeriod::Modern,
            ] {
                action = action.or(comparison_chip(ui, period, current));
            }
            action.or(custom_comparison(ui, current))
        })
        .inner;
    if current.needs_older_archive() {
        if let Some(note) = older_archive_note(older_status) {
            ui.label(theme::text(
                note,
                theme::sans(11.5),
                theme::colors(ui).muted,
            ))
            .on_hover_text("Select the baseline again to request this city's older records.");
        }
    }
    comparison
}

fn comparison_chip(ui: &mut Ui, period: BaselinePeriod, current: BaselinePeriod) -> Option<Action> {
    let selected = period == current;
    let response = theme::chip(ui, period.label(), selected).on_hover_text(format!(
        "{} Set the comparison card baseline; chart lines are controlled separately.",
        period.description(),
    ));
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, period.label())
    });
    // An already selected baseline can be requested again after switching cities or
    // after a failed download. The weather cache deduplicates successful and pending jobs.
    (response.clicked() && (!selected || period.needs_older_archive()))
        .then_some(Action::SetComparisonPeriod(period))
}

fn custom_comparison(ui: &mut Ui, current: BaselinePeriod) -> Option<Action> {
    const DIVIDER_WIDTH: f32 = 6.0;
    let custom = BaselinePeriod::Custom;
    let muted = theme::colors(ui).muted;
    let note = ui
        .painter()
        .layout_no_wrap("(90-year average)".into(), theme::sans(11.5), muted);
    let label = ui
        .painter()
        .layout_no_wrap(custom.label().into(), theme::strong(12.0), muted);
    let spacing = ui.spacing();
    let width = DIVIDER_WIDTH
        + label.size().x
        + note.size().x
        + 2.0 * (spacing.button_padding.x + spacing.item_spacing.x);
    // Wrap the divider, chip, and caption together so the divider is never left behind.
    ui.allocate_ui_with_layout(
        vec2(width, spacing.interact_size.y),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add(Separator::default().spacing(DIVIDER_WIDTH).shrink(6.0));
            let action = comparison_chip(ui, custom, current);
            ui.label(note);
            action
        },
    )
    .inner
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
