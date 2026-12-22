//! Direct requests to NOAA, NWS and RCC ACIS, with a small in-memory cache for the pilot stations.
//!
//! The UI calls `refresh` for the open city. Each due request runs off the UI thread and only
//! writes to that station's result slot. No request is made from the demo archive or Home.

mod acis;
mod archived_forecast;
mod forecast;
mod noaa;
mod nws;
#[cfg(test)]
mod tests;

pub(crate) use archived_forecast::ArchivedForecast;
pub(crate) use forecast::{forecast_url, PointForecast, FORECAST_DAYS};
pub(crate) use nws::observation_url;

use crate::{
    archive::{DailyArchive, DailySource, Weather},
    catalog::{Place, Station},
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use forecast::Forecast;
use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const ARCHIVE_REFRESH: chrono::TimeDelta = chrono::TimeDelta::hours(24);
const OBSERVATION_REFRESH: chrono::TimeDelta = chrono::TimeDelta::minutes(15);
const RECENT_REFRESH: chrono::TimeDelta = chrono::TimeDelta::hours(1);
const FORECAST_REFRESH: chrono::TimeDelta = chrono::TimeDelta::minutes(30);
const ARCHIVED_FORECAST_REFRESH: chrono::TimeDelta = chrono::TimeDelta::hours(24);
const RETRY_DELAY: chrono::TimeDelta = chrono::TimeDelta::minutes(1);
const USER_AGENT: &str = concat!(
    "Alnomac/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/jkislin/almanac)"
);

type FetchResult<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy)]
pub(crate) struct Observation {
    pub(crate) reported_at: DateTime<Utc>,
    pub(crate) temperature_c: f64,
}

#[derive(Clone, Copy)]
pub(crate) enum Status<'a, T> {
    Loading,
    Unavailable,
    Ready { value: &'a T, refresh_failed: bool },
}

impl<'a, T> Status<'a, T> {
    pub(crate) fn value(&self) -> Option<&'a T> {
        match self {
            Self::Ready { value, .. } => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn refresh_failed(&self) -> bool {
        matches!(
            self,
            Self::Ready {
                refresh_failed: true,
                ..
            }
        )
    }
}

/// Keep alternatives separate. Automatic history can use ACIS to fill a gap, but this type
/// cannot supply a forecast to the archive or its statistics.
#[derive(Clone, Copy, Default)]
pub(crate) struct DailyReports<'a> {
    pub(crate) noaa: Option<&'a DailyArchive>,
    pub(crate) acis: Option<&'a DailyArchive>,
}

impl<'a> DailyReports<'a> {
    pub(crate) fn noaa_on(self, date: NaiveDate) -> Option<Weather> {
        self.noaa?.get(&date).copied()
    }

    pub(crate) fn acis_on(self, date: NaiveDate) -> Option<Weather> {
        self.acis?.get(&date).copied()
    }

    pub(crate) fn observed(self, date: NaiveDate) -> Option<(Weather, DailySource)> {
        self.noaa_on(date)
            .map(|weather| (weather, DailySource::Noaa))
            .or_else(|| {
                self.acis_on(date)
                    .map(|weather| (weather, DailySource::Acis))
            })
    }
}

struct Feed<T> {
    value: Option<T>,
    pending: Option<Receiver<Option<T>>>,
    next_request: Option<DateTime<Utc>>,
    refresh_failed: bool,
}

impl<T> Default for Feed<T> {
    fn default() -> Self {
        Self {
            value: None,
            pending: None,
            next_request: None,
            refresh_failed: false,
        }
    }
}

impl<T: Send + 'static> Feed<T> {
    fn refresh(
        &mut self,
        now: DateTime<Utc>,
        interval: chrono::TimeDelta,
        wake: impl FnOnce() + Send + 'static,
        fetch: impl FnOnce() -> FetchResult<T> + Send + 'static,
    ) {
        self.refresh_with(now, interval, wake, fetch, |_, _| {});
    }

    fn refresh_with(
        &mut self,
        now: DateTime<Utc>,
        interval: chrono::TimeDelta,
        wake: impl FnOnce() + Send + 'static,
        fetch: impl FnOnce() -> FetchResult<T> + Send + 'static,
        merge: impl FnOnce(&mut T, &T),
    ) {
        if let Some(pending) = &self.pending {
            match pending.try_recv() {
                Ok(Some(mut value)) => {
                    if let Some(previous) = &self.value {
                        merge(&mut value, previous);
                    }
                    self.value = Some(value);
                    self.refresh_failed = false;
                    self.next_request = Some(now + interval);
                }
                Ok(None) | Err(TryRecvError::Disconnected) => {
                    self.refresh_failed = true;
                    self.next_request = Some(now + RETRY_DELAY);
                }
                Err(TryRecvError::Empty) => return,
            }
            self.pending = None;
        }

        if self.next_request.is_some_and(|next| next > now) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("weather request".into())
            .spawn(move || {
                let result = match fetch() {
                    Ok(value) => Some(value),
                    Err(error) => {
                        eprintln!("Alnomac weather request failed: {error}");
                        None
                    }
                };
                let _ = sender.send(result);
                wake();
            });
        if worker.is_ok() {
            self.pending = Some(receiver);
        } else {
            self.refresh_failed = true;
            self.next_request = Some(now + RETRY_DELAY);
        }
    }

    fn status(&self) -> Status<'_, T> {
        if let Some(value) = &self.value {
            Status::Ready {
                value,
                refresh_failed: self.refresh_failed,
            }
        } else if self.refresh_failed && self.pending.is_none() {
            Status::Unavailable
        } else {
            Status::Loading
        }
    }
}

#[derive(Default)]
struct StationFeeds {
    archive: Feed<DailyArchive>,
    recent: Feed<DailyArchive>,
    current: Feed<Observation>,
    forecast: Feed<Forecast>,
    archived_forecasts: ArchivedForecasts,
}

/// A small, per-station cache of explicitly opened past dates, including misses.
#[derive(Default)]
struct ArchivedForecasts {
    requested: Option<NaiveDate>,
    feed: Feed<Option<ArchivedForecast>>,
    cache: Vec<(NaiveDate, Option<ArchivedForecast>)>,
}

impl ArchivedForecasts {
    fn store(&mut self, date: NaiveDate, reading: Option<ArchivedForecast>) {
        const SAVED_DATES: usize = 45; // Roughly one visited date for every year since 1980.
        self.cache.retain(|(cached, _)| *cached != date);
        if self.cache.len() == SAVED_DATES {
            self.cache.remove(0);
        }
        self.cache.push((date, reading));
    }

    fn reading(&self, date: NaiveDate) -> Option<&ArchivedForecast> {
        self.cache
            .iter()
            .find(|(cached, _)| *cached == date)?
            .1
            .as_ref()
    }

    fn change_target(&mut self, date: NaiveDate) -> bool {
        if self.requested == Some(date) {
            return true;
        }
        if let (Some(previous), Some(pending)) = (self.requested, &self.feed.pending) {
            match pending.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Ok(Some(reading)) => self.store(previous, reading),
                _ => {}
            }
        }
        self.requested = Some(date);
        self.feed = Feed::default();
        true
    }
}

pub(crate) struct WeatherData {
    /// `None` in UI tests; fixtures use the same cache and view code without network access.
    agent: Option<ureq::Agent>,
    stations: HashMap<&'static str, StationFeeds>,
}

impl WeatherData {
    pub(crate) fn new() -> Self {
        use ureq::tls::{RootCerts, TlsConfig};

        let agent = ureq::Agent::config_builder()
            .user_agent(USER_AGENT)
            .https_only(true)
            .timeout_global(Some(REQUEST_TIMEOUT))
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build()
            .new_agent();
        Self {
            agent: Some(agent),
            stations: HashMap::new(),
        }
    }

    pub(crate) fn refresh(
        &mut self,
        place: &Place,
        date: NaiveDate,
        show_current: bool,
        now: DateTime<Utc>,
        wake: impl FnOnce() + Clone + Send + 'static,
    ) {
        let Some(agent) = &self.agent else { return };
        let Some(station) = place.station() else {
            return;
        };
        let today = place.local_day(now);
        let feeds = self.stations.entry(station.city_id).or_default();
        if let Some(yesterday) = today.pred_opt() {
            let agent = agent.clone();
            if yesterday.year() >= crate::archive::FIRST_YEAR {
                feeds
                    .archive
                    .refresh(now, ARCHIVE_REFRESH, wake.clone(), move || {
                        noaa::fetch(&agent, station, yesterday)
                    });
            }
        }
        let recent_agent = agent.clone();
        feeds
            .recent
            .refresh(now, RECENT_REFRESH, wake.clone(), move || {
                acis::fetch(&recent_agent, station, today)
            });
        if show_current {
            let agent = agent.clone();
            feeds
                .current
                .refresh(now, OBSERVATION_REFRESH, wake.clone(), move || {
                    nws::fetch(&agent, station)
                });
        }
        // Even when viewing an older instance, an upcoming date with the same month and day
        // belongs on that chart (including a forecast across New Year's Day).
        let calendar_day = crate::archive::CalendarDay::from(date);
        let forecast_on_chart = (0..=FORECAST_DAYS.num_days()).any(|days| {
            today
                .checked_add_signed(chrono::TimeDelta::days(days))
                .is_some_and(|date| crate::archive::CalendarDay::from(date) == calendar_day)
        });
        let zone = place.time_zone();
        if forecast_on_chart {
            let agent = agent.clone();
            feeds.forecast.refresh_with(
                now,
                FORECAST_REFRESH,
                wake.clone(),
                move || forecast::fetch(&agent, station, zone),
                |updated, previous| updated.retain_recent(previous, today),
            );
        }

        let archive = feeds.archive.status();
        let recent = feeds.recent.status();
        let reports = DailyReports {
            noaa: archive.value(),
            acis: recent.value(),
        };
        let missing = |day| {
            archived_forecast::supports(day)
                && reports.observed(day).is_none()
                && !feeds
                    .forecast
                    .value
                    .as_ref()
                    .is_some_and(|forecast| forecast.reading(day).is_some())
                && !feeds
                    .archived_forecasts
                    .cache
                    .iter()
                    .any(|(cached, _)| *cached == day)
        };
        if !matches!(archive, Status::Loading) && !matches!(recent, Status::Loading) {
            // Look up an open past gap, plus the current year's completed counterpart to an
            // older selection. Don't issue a request for every empty year in the chart.
            let selected_gap = (date < today && missing(date)).then_some(date);
            let recent_gap = calendar_day
                .in_year(today.year())
                .filter(|&day| day < today && today - day <= acis::RECENT_DAYS && missing(day));
            if let Some(target) = selected_gap.or(recent_gap) {
                refresh_archived_forecast(
                    &mut feeds.archived_forecasts,
                    target,
                    now,
                    agent,
                    station,
                    zone,
                    wake,
                );
            }
        }
    }

    pub(crate) fn archive(&self, station: &Station) -> Status<'_, DailyArchive> {
        self.stations
            .get(station.city_id)
            .map_or_else(|| self.initial_status(), |feeds| feeds.archive.status())
    }

    pub(crate) fn current(&self, station: &Station) -> Status<'_, Observation> {
        self.stations
            .get(station.city_id)
            .map_or_else(|| self.initial_status(), |feeds| feeds.current.status())
    }

    pub(crate) fn recent(&self, station: &Station) -> Status<'_, DailyArchive> {
        self.stations
            .get(station.city_id)
            .map_or_else(|| self.initial_status(), |feeds| feeds.recent.status())
    }

    pub(crate) fn point_forecast(
        &self,
        station: &Station,
        date: NaiveDate,
    ) -> Status<'_, PointForecast> {
        let status = self
            .stations
            .get(station.city_id)
            .map_or_else(|| self.initial_status(), |feeds| feeds.forecast.status());
        match status {
            Status::Ready {
                value,
                refresh_failed,
            } => value.status(date, refresh_failed),
            Status::Loading => Status::Loading,
            Status::Unavailable => Status::Unavailable,
        }
    }

    pub(crate) fn archived_forecast(
        &self,
        station: &Station,
        date: NaiveDate,
    ) -> Status<'_, ArchivedForecast> {
        if !archived_forecast::supports(date) {
            return Status::Unavailable;
        }
        let Some(feeds) = self.stations.get(station.city_id) else {
            return self.initial_status();
        };
        let archived = &feeds.archived_forecasts;
        if let Some(value) = archived.reading(date) {
            Status::Ready {
                value,
                refresh_failed: false,
            }
        } else if archived.cache.iter().any(|(cached, _)| *cached == date) {
            Status::Unavailable
        } else if archived.requested == Some(date) {
            match archived.feed.status() {
                Status::Loading => Status::Loading,
                _ => Status::Unavailable,
            }
        } else {
            self.initial_status()
        }
    }

    fn initial_status<T>(&self) -> Status<'_, T> {
        if self.agent.is_some() {
            Status::Loading
        } else {
            Status::Unavailable
        }
    }

    #[cfg(test)]
    pub(crate) fn offline() -> Self {
        Self {
            agent: None,
            stations: HashMap::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn load_fixture(
        &mut self,
        station: &Station,
        csv: &str,
        json: &str,
        through: NaiveDate,
    ) {
        let feeds = self.stations.entry(station.city_id).or_default();
        feeds.archive.value = Some(noaa::parse(csv.as_bytes(), station, through).unwrap());
        feeds.current.value = Some(nws::parse(json.as_bytes()).unwrap());
    }

    #[cfg(test)]
    pub(crate) fn load_recent_fixture(
        &mut self,
        place: &Place,
        recent: &str,
        forecast: &str,
        today: NaiveDate,
    ) {
        let station = place.station().unwrap();
        let feeds = self.stations.entry(station.city_id).or_default();
        feeds.recent.value = Some(acis::parse(recent.as_bytes(), station, today).unwrap());
        feeds.forecast.value =
            Some(forecast::parse(forecast.as_bytes(), place.time_zone()).unwrap());
    }

    #[cfg(test)]
    pub(crate) fn load_archived_forecast_fixture(
        &mut self,
        place: &Place,
        date: NaiveDate,
        run: DateTime<Utc>,
        data: &str,
    ) {
        let station = place.station().unwrap();
        let forecast = archived_forecast::parse(
            data.as_bytes(),
            station,
            date,
            place.time_zone(),
            run,
            "https://example.com".to_owned(),
        )
        .unwrap();
        self.stations
            .entry(station.city_id)
            .or_default()
            .archived_forecasts
            .store(date, forecast);
    }
}

fn refresh_archived_forecast(
    forecasts: &mut ArchivedForecasts,
    date: NaiveDate,
    now: DateTime<Utc>,
    agent: &ureq::Agent,
    station: &'static Station,
    zone: chrono_tz::Tz,
    wake: impl FnOnce() + Send + 'static,
) {
    if !forecasts.change_target(date) {
        return;
    }
    let agent = agent.clone();
    forecasts
        .feed
        .refresh(now, ARCHIVED_FORECAST_REFRESH, wake, move || {
            archived_forecast::fetch(&agent, station, date, zone)
        });
    if let Some(reading) = forecasts.feed.value.take() {
        forecasts.store(date, reading);
    }
}
