//! Daily source priority and display values, independent of the UI.

use super::{
    acis::AreaArchive, archived_forecast, ArchivedForecast, AreaReport, Observation, PointForecast,
    StationFeeds, Status,
};
use crate::{
    archive::{DailyArchive, TemperatureKind, Weather, FIRST_DATE},
    catalog::Station,
};
use chrono::NaiveDate;

/// Summary for the city header: any ready feed is enough to use the page.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Availability {
    Unavailable,
    Loading,
    Available,
}

fn availability<T>(status: Status<'_, T>) -> Availability {
    match status {
        Status::Unavailable => Availability::Unavailable,
        Status::Loading => Availability::Loading,
        Status::Ready { .. } => Availability::Available,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DailySource {
    #[default]
    Automatic,
    Noaa,
    Acis,
    ThreadEx,
    Forecast,
    ArchivedForecast,
}

impl DailySource {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Noaa => "NOAA/NCEI archive",
            Self::Acis => "RCC ACIS (preliminary)",
            Self::ThreadEx => "Saranac Lake Area (ThreadEx)",
            Self::Forecast => "NWS forecast",
            Self::ArchivedForecast => "Archived forecast* (GFS MOS)",
        }
    }
}

const OBSERVATION_SOURCES: [DailySource; 3] =
    [DailySource::Noaa, DailySource::Acis, DailySource::ThreadEx];

/// A read-only view over one station's feeds, shared by the daily card and its history.
pub(crate) struct StationWeather<'a> {
    pub(crate) station: &'static Station,
    pub(super) today: NaiveDate,
    pub(super) feeds: Option<&'a StationFeeds>,
    pub(super) online: bool,
    pub(super) older_loading: bool,
    pub(super) older_busy: bool,
}

impl<'a> StationWeather<'a> {
    pub(crate) fn archive(&self) -> Status<'a, DailyArchive> {
        self.feeds
            .map_or(self.initial_status(), |feeds| feeds.archive.status())
    }

    pub(crate) fn recent(&self) -> Status<'a, DailyArchive> {
        self.feeds
            .map_or(self.initial_status(), |feeds| feeds.recent.status())
    }

    pub(super) fn area(&self) -> Status<'a, AreaArchive> {
        if self.station.threadex.is_none() {
            return Status::Unavailable;
        }
        self.feeds
            .map_or(self.initial_status(), |feeds| feeds.area.status())
    }

    pub(crate) fn station_history_loading(&self) -> bool {
        matches!(self.archive(), Status::Loading) || matches!(self.recent(), Status::Loading)
    }

    pub(crate) fn history_loading(&self) -> bool {
        self.station_history_loading() || matches!(self.area(), Status::Loading)
    }

    pub(crate) fn uses_area(&self, date: NaiveDate) -> bool {
        self.station
            .threadex
            .is_some_and(|series| date < series.station_start)
    }

    pub(crate) fn area_availability(&self) -> Availability {
        availability(self.area())
    }

    pub(crate) fn area_refresh_failed(&self) -> bool {
        self.area().refresh_failed()
    }

    pub(crate) fn has_history(&self) -> bool {
        self.has_station_history()
            || self.area().value().is_some()
            || self.older_status() == super::OlderStatus::Loaded
    }

    pub(crate) fn has_station_history(&self) -> bool {
        self.archive().value().is_some() || self.recent().value().is_some()
    }

    pub(crate) fn history_refresh_failed(&self) -> bool {
        self.archive().refresh_failed()
            || self.recent().refresh_failed()
            || self.area_refresh_failed()
    }

    pub(crate) fn availability(&self, date: NaiveDate) -> Availability {
        let current = if date == self.today {
            self.current()
        } else {
            Status::Unavailable
        };
        self.history_availability()
            .max(availability(self.forecast(date)))
            .max(availability(self.archived_forecast(date)))
            .max(availability(current))
    }

    pub(crate) fn history_availability(&self) -> Availability {
        availability(self.archive())
            .max(availability(self.recent()))
            .max(self.area_availability())
    }

    pub(crate) fn observation(&self, date: NaiveDate) -> Option<(Weather, DailySource)> {
        OBSERVATION_SOURCES
            .into_iter()
            .find_map(|source| Some((self.reading(date, source)?.observation()?, source)))
    }

    pub(crate) fn current(&self) -> Status<'a, Observation> {
        self.feeds
            .map_or(self.initial_status(), |feeds| feeds.current.status())
    }

    pub(crate) fn forecast(&self, date: NaiveDate) -> Status<'a, PointForecast> {
        match self
            .feeds
            .map_or(self.initial_status(), |feeds| feeds.forecast.status())
        {
            Status::Ready {
                value,
                refresh_failed,
            } => value
                .reading(date)
                .map_or(Status::Unavailable, |value| Status::Ready {
                    value,
                    refresh_failed,
                }),
            Status::Loading => Status::Loading,
            Status::Unavailable => Status::Unavailable,
        }
    }

    pub(crate) fn archived_forecast(&self, date: NaiveDate) -> Status<'a, ArchivedForecast> {
        if date >= self.today || !archived_forecast::supports(date) {
            return Status::Unavailable;
        }
        self.feeds
            .and_then(|feeds| feeds.archived_forecasts.status(date))
            .unwrap_or_else(|| self.initial_status())
    }

    pub(super) fn needs_archived_forecast(&self, date: NaiveDate) -> bool {
        date < self.today
            && archived_forecast::supports(date)
            && !self
                .feeds
                .is_some_and(|feeds| feeds.archived_forecasts.cached(date).is_some())
            && self.observation(date).is_none()
            && self.forecast(date).value().is_none()
    }

    fn initial_status<T>(&self) -> Status<'a, T> {
        if self.online {
            Status::Loading
        } else {
            Status::Unavailable
        }
    }

    fn reading(&self, date: NaiveDate, source: DailySource) -> Option<DailyReading<'a>> {
        let completed = date < self.today;
        let area = self.uses_area(date);
        if date < FIRST_DATE {
            return match source {
                DailySource::Noaa if completed && !area => Some(DailyReading::Observed {
                    weather: *self.older_station()?.get(&date)?,
                    source,
                }),
                DailySource::ThreadEx if completed && area => {
                    self.older_area()?.get(&date).map(DailyReading::Area)
                }
                _ => None,
            };
        }
        let reports = match source {
            DailySource::Noaa if completed && !area => self.archive(),
            DailySource::Acis if completed && !area => self.recent(),
            DailySource::ThreadEx if completed && area => {
                return self.area().value()?.get(&date).map(DailyReading::Area);
            }
            DailySource::Forecast => {
                return self.forecast(date).value().map(DailyReading::Forecast)
            }
            DailySource::ArchivedForecast => {
                return self
                    .archived_forecast(date)
                    .value()
                    .map(DailyReading::ArchivedForecast)
            }
            _ => return None,
        };
        let weather = *reports.value()?.get(&date)?;
        Some(DailyReading::Observed { weather, source })
    }

    pub(crate) fn readings(
        &self,
        date: NaiveDate,
    ) -> impl Iterator<Item = (DailySource, DailyReading<'a>)> + Clone + '_ {
        OBSERVATION_SOURCES
            .into_iter()
            .chain([DailySource::Forecast, DailySource::ArchivedForecast])
            .filter_map(move |source| Some((source, self.reading(date, source)?)))
    }

    pub(crate) fn choose(&self, date: NaiveDate, source: DailySource) -> Option<DailyReading<'a>> {
        self.reading(date, source)
            .or_else(|| self.readings(date).next().map(|(_, reading)| reading))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum DailyReading<'a> {
    Observed {
        weather: Weather,
        source: DailySource,
    },
    Area(&'a AreaReport),
    Forecast(&'a PointForecast),
    ArchivedForecast(&'a ArchivedForecast),
}

impl DailyReading<'_> {
    pub(crate) fn observation(self) -> Option<Weather> {
        match self {
            Self::Observed { weather, .. } => Some(weather),
            Self::Area(report) => Some(report.weather),
            Self::Forecast(_) | Self::ArchivedForecast(_) => None,
        }
    }

    pub(crate) fn temperatures(self) -> Reading {
        match self {
            Self::Observed { weather, source } => Reading::observed(weather, source),
            Self::Area(report) => Reading::observed(report.weather, DailySource::ThreadEx),
            Self::Forecast(forecast) => Reading {
                high_c: forecast.day.high_c,
                low_c: forecast.day.overnight_low_c,
                source: DailySource::Forecast,
                precip_mm: None,
            },
            Self::ArchivedForecast(day) => Reading {
                high_c: day.high_c,
                low_c: day.morning_low_c,
                source: DailySource::ArchivedForecast,
                precip_mm: None,
            },
        }
    }
}

/// Values shown in the UI. A forecast may have only one temperature and has no precipitation.
#[derive(Clone, Copy, Default)]
pub(crate) struct Reading {
    pub(crate) high_c: Option<f64>,
    pub(crate) low_c: Option<f64>,
    pub(crate) source: DailySource,
    pub(crate) precip_mm: Option<f64>,
}

impl Reading {
    pub(crate) fn observed(weather: Weather, source: DailySource) -> Self {
        Self {
            high_c: Some(weather.high_c),
            low_c: Some(weather.low_c),
            source,
            precip_mm: weather.precip_mm,
        }
    }

    // An aggregate's real sources are retained separately; it is neither a daily report nor a forecast.
    pub(crate) fn from_period(weather: Weather) -> Self {
        Self::observed(weather, DailySource::Automatic)
    }

    pub(crate) fn temperature(self, kind: TemperatureKind) -> Option<f64> {
        match kind {
            TemperatureKind::High => self.high_c,
            TemperatureKind::Low => self.low_c,
            TemperatureKind::Midpoint => Some(TemperatureKind::midpoint(self.high_c?, self.low_c?)),
        }
    }

    pub(crate) fn temperature_label(self, kind: TemperatureKind) -> &'static str {
        match (kind, self.source) {
            (TemperatureKind::Low, DailySource::Forecast) => "Overnight low",
            (TemperatureKind::Low, DailySource::ArchivedForecast) => "Morning low",
            _ => kind.label(),
        }
    }

    pub(crate) fn marked(self) -> bool {
        self.source == DailySource::Acis || self.is_forecast()
    }

    pub(crate) fn day_type(self) -> &'static str {
        match self.source {
            DailySource::Automatic => "No daily reading",
            DailySource::Noaa => "NOAA/NCEI observation",
            DailySource::Acis => "Preliminary RCC ACIS observation",
            DailySource::ThreadEx => "Saranac Lake Area observation (ThreadEx)",
            DailySource::Forecast => "NWS forecast",
            DailySource::ArchivedForecast => "Archived forecast (GFS MOS)",
        }
    }

    pub(crate) fn is_forecast(self) -> bool {
        matches!(
            self.source,
            DailySource::Forecast | DailySource::ArchivedForecast
        )
    }
}
