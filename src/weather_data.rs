//! Background requests and an in-memory cache for the pilot stations.
//!
//! The UI calls `refresh` for the open city. Each due request runs off the UI thread and only
//! writes to that station's result slot. No request is made on Home.

mod acis;
mod archived_forecast;
mod forecast;
mod noaa;
mod nws;
mod older;
mod periods;
mod readings;
#[cfg(test)]
mod tests;

pub(crate) use acis::AreaReport;
pub(crate) use archived_forecast::ArchivedForecast;
pub(crate) use forecast::{FORECAST_DAYS, PointForecast, forecast_url};
pub(crate) use nws::observation_url;
pub(crate) use older::OlderStatus;
pub(crate) use periods::{CoveredPeriods, ObservationSite, ObservedPeriod};
pub(crate) use readings::{Availability, DailyReading, DailySource, Reading, StationWeather};

use crate::{
    archive::{CalendarDay, DailyArchive},
    catalog::{Place, Station},
};
use chrono::{DateTime, Datelike, NaiveDate, TimeDelta, Utc};
use forecast::Forecast;
use older::OlderArchive;
use std::{
    collections::{HashMap, VecDeque},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const ARCHIVE_REFRESH: TimeDelta = TimeDelta::hours(24);
const OBSERVATION_REFRESH: TimeDelta = TimeDelta::minutes(15);
const RECENT_REFRESH: TimeDelta = TimeDelta::hours(1);
const FORECAST_REFRESH: TimeDelta = TimeDelta::minutes(30);
const RETRY_DELAY: TimeDelta = TimeDelta::minutes(1);
const SMALL_JSON_LIMIT: u64 = 256 * 1024;
const USER_AGENT: &str = concat!(
    "Alnomac/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/jkislin/almanac)"
);

type FetchResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Reject missing sentinels, nonfinite values, and implausible temperatures at the feed boundary.
fn usable_celsius(value: f64) -> Option<f64> {
    (-100.0..=70.0).contains(&value).then_some(value)
}

fn fahrenheit_to_celsius(value: f64) -> f64 {
    (value - 32.0) / 1.8
}

/// Shared response limit; each feed still defines its URL, query, and parser.
fn bounded_body(
    request: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
    max_bytes: u64,
) -> FetchResult<ureq::BodyReader<'static>> {
    Ok(request
        .call()?
        .into_body()
        .into_with_config()
        .limit(max_bytes)
        .reader())
}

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

struct PendingRequest<T> {
    requested_at: DateTime<Utc>,
    receiver: Receiver<Option<T>>,
}

struct Feed<T> {
    value: Option<T>,
    pending: Option<PendingRequest<T>>,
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
        interval: TimeDelta,
        agent: &ureq::Agent,
        wake: &(impl FnOnce() + Clone + Send + 'static),
        fetch: impl FnOnce(&ureq::Agent) -> FetchResult<T> + Send + 'static,
    ) {
        self.collect(interval, |_, _| {});
        self.request(now, agent, wake, fetch);
    }

    /// Applies a finished request without blocking or discarding a previous value on failure.
    fn collect(&mut self, interval: TimeDelta, merge: impl FnOnce(&mut T, &T)) {
        let Some(pending) = &self.pending else { return };
        match pending.receiver.try_recv() {
            Ok(Some(mut value)) => {
                if let Some(previous) = &self.value {
                    merge(&mut value, previous);
                }
                self.value = Some(value);
                self.refresh_failed = false;
                self.next_request = Some(pending.requested_at + interval);
            }
            Ok(None) | Err(TryRecvError::Disconnected) => {
                self.refresh_failed = true;
                self.next_request = Some(pending.requested_at + RETRY_DELAY);
            }
            Err(TryRecvError::Empty) => return,
        }
        self.pending = None;
    }

    fn request(
        &mut self,
        now: DateTime<Utc>,
        agent: &ureq::Agent,
        wake: &(impl FnOnce() + Clone + Send + 'static),
        fetch: impl FnOnce(&ureq::Agent) -> FetchResult<T> + Send + 'static,
    ) {
        if self.pending.is_some() || self.next_request.is_some_and(|next| next > now) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let agent = agent.clone();
        let wake = wake.clone();
        let worker = std::thread::Builder::new()
            .name("weather request".into())
            .spawn(move || {
                let result = match fetch(&agent) {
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
            self.pending = Some(PendingRequest {
                requested_at: now,
                receiver,
            });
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
    area: Feed<acis::AreaArchive>,
    older: Option<OlderArchive>,
    older_failed: bool,
    recent: Feed<DailyArchive>,
    current: Feed<Observation>,
    forecast: Feed<Forecast>,
    archived_forecasts: ArchivedForecasts,
}

/// A small, per-station cache of explicitly opened past dates, including misses.
#[derive(Default)]
struct ArchivedForecasts {
    target: Option<(NaiveDate, Feed<Option<ArchivedForecast>>)>,
    cache: VecDeque<(NaiveDate, Option<ArchivedForecast>)>,
}

impl ArchivedForecasts {
    fn store(&mut self, date: NaiveDate, reading: Option<ArchivedForecast>) {
        const SAVED_DATES: usize = 45;
        self.cache.retain(|(cached, _)| *cached != date);
        if self.cache.len() == SAVED_DATES {
            self.cache.pop_front();
        }
        self.cache.push_back((date, reading));
    }

    /// Outer `None` means not checked yet. Inner `None` is a successfully checked gap.
    fn cached(&self, date: NaiveDate) -> Option<Option<&ArchivedForecast>> {
        self.cache
            .iter()
            .find(|(cached, _)| *cached == date)
            .map(|(_, reading)| reading.as_ref())
    }

    fn collect(&mut self) {
        let Some((date, feed)) = &mut self.target else {
            return;
        };
        // Successful responses (including gaps) are kept until evicted, not refreshed.
        feed.collect(TimeDelta::zero(), |_, _| {});
        if let Some(reading) = feed.value.take() {
            let date = *date;
            self.store(date, reading);
            self.target = None;
        }
    }

    fn request(
        &mut self,
        date: NaiveDate,
        now: DateTime<Utc>,
        agent: &ureq::Agent,
        wake: &(impl FnOnce() + Clone + Send + 'static),
        fetch: impl FnOnce(&ureq::Agent) -> FetchResult<Option<ArchivedForecast>> + Send + 'static,
    ) {
        if let Some((target, feed)) = &self.target {
            if feed.pending.is_some() {
                return;
            }
            if *target != date {
                self.target = None;
            }
        }
        let (_, feed) = self.target.get_or_insert_with(|| (date, Feed::default()));
        feed.request(now, agent, wake, fetch);
    }

    fn status(&self, date: NaiveDate) -> Option<Status<'_, ArchivedForecast>> {
        if let Some(reading) = self.cached(date) {
            return Some(reading.map_or(Status::Unavailable, |value| Status::Ready {
                value,
                refresh_failed: false,
            }));
        }
        let (_, feed) = self.target.as_ref().filter(|(target, _)| *target == date)?;
        Some(match feed.status() {
            Status::Loading => Status::Loading,
            _ => Status::Unavailable,
        })
    }
}

pub(crate) struct WeatherData {
    /// `None` in UI tests; fixtures use the same cache and view code without network access.
    agent: Option<ureq::Agent>,
    stations: HashMap<&'static str, StationFeeds>,
    older_request: Option<(&'static str, Receiver<Option<OlderArchive>>)>,
    older_queue: VecDeque<&'static Station>,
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
            older_request: None,
            older_queue: VecDeque::new(),
        }
    }

    pub(crate) fn station_weather(
        &self,
        station: &'static Station,
        today: NaiveDate,
    ) -> StationWeather<'_> {
        StationWeather {
            station,
            today,
            feeds: self.stations.get(station.ghcn_id),
            online: self.agent.is_some(),
            older_pending: self.pending_older_status(station),
        }
    }

    pub(crate) fn refresh(
        &mut self,
        place: &'static Place,
        selected_day: Option<NaiveDate>,
        today: NaiveDate,
        now: DateTime<Utc>,
        wake: impl FnOnce() + Clone + Send + 'static,
    ) {
        let Some(agent) = &self.agent else { return };
        let station = &place.station;
        let feeds = self.stations.entry(station.ghcn_id).or_default();
        if let Some(yesterday) = today
            .pred_opt()
            .filter(|&date| date >= station.archive_start())
        {
            feeds
                .archive
                .refresh(now, ARCHIVE_REFRESH, agent, &wake, move |agent| {
                    noaa::fetch(agent, station, yesterday)
                });
        }
        if let Some(series) = station.threadex {
            feeds
                .area
                .refresh(now, ARCHIVE_REFRESH, agent, &wake, move |agent| {
                    acis::fetch_area(agent, series)
                });
        }
        feeds
            .recent
            .refresh(now, RECENT_REFRESH, agent, &wake, move |agent| {
                acis::fetch(agent, station, today)
            });
        // Period views use only the daily observation archives.
        let Some(date) = selected_day else { return };
        if date == today {
            feeds
                .current
                .refresh(now, OBSERVATION_REFRESH, agent, &wake, move |agent| {
                    nws::fetch(agent, station)
                });
        }
        // Even when viewing an older instance, an upcoming date with the same month and day
        // belongs on that chart (including a forecast across New Year's Day).
        let calendar_day = CalendarDay::from(date);
        let forecast_on_chart = (0..=FORECAST_DAYS.num_days()).any(|days| {
            today
                .checked_add_signed(TimeDelta::days(days))
                .is_some_and(|date| CalendarDay::from(date) == calendar_day)
        });
        let zone = place.time_zone();
        feeds
            .forecast
            .collect(FORECAST_REFRESH, |updated, previous| {
                updated.retain_recent(previous, today);
            });
        if forecast_on_chart {
            feeds.forecast.request(now, agent, &wake, move |agent| {
                forecast::fetch(agent, station, zone)
            });
        }

        // A response still belongs to the date we requested if the user browses away.
        feeds.archived_forecasts.collect();
        if let Some(target) = archived_forecast_target(feeds, station, date, today) {
            feeds
                .archived_forecasts
                .request(target, now, agent, &wake, move |agent| {
                    archived_forecast::fetch(agent, station, target, zone)
                });
        }
    }

    #[cfg(test)]
    pub(crate) fn offline() -> Self {
        Self {
            agent: None,
            stations: HashMap::new(),
            older_request: None,
            older_queue: VecDeque::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn load_archive_fixture(
        &mut self,
        station: &Station,
        csv: &str,
        through: NaiveDate,
    ) {
        let feeds = self.stations.entry(station.ghcn_id).or_default();
        feeds.archive.value = Some(noaa::parse(csv.as_bytes(), station, through).unwrap());
    }

    #[cfg(test)]
    pub(crate) fn load_observation_fixture(
        &mut self,
        station: &Station,
        reported_at: DateTime<Utc>,
        temperature_c: f64,
    ) {
        self.stations
            .entry(station.ghcn_id)
            .or_default()
            .current
            .value = Some(Observation {
            reported_at,
            temperature_c,
        });
    }

    #[cfg(test)]
    pub(crate) fn load_recent_fixture(
        &mut self,
        place: &Place,
        recent: &str,
        forecast: &str,
        today: NaiveDate,
    ) {
        let station = &place.station;
        let feeds = self.stations.entry(station.ghcn_id).or_default();
        feeds.recent.value = Some(acis::parse(recent.as_bytes(), station, today).unwrap());
        feeds.forecast.value =
            Some(forecast::parse(forecast.as_bytes(), place.time_zone()).unwrap());
    }

    #[cfg(test)]
    pub(crate) fn load_area_fixture(&mut self, station: &Station, data: &str) {
        self.stations.entry(station.ghcn_id).or_default().area.value =
            Some(acis::parse_area(data.as_bytes(), station.threadex.unwrap()).unwrap());
    }

    #[cfg(test)]
    pub(crate) fn load_archived_forecast_fixture(
        &mut self,
        place: &Place,
        date: NaiveDate,
        run: DateTime<Utc>,
        data: &str,
    ) {
        let station = &place.station;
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
            .entry(station.ghcn_id)
            .or_default()
            .archived_forecasts
            .store(date, forecast);
    }
}

/// Look up the selected gap first, then its current-year counterpart if recently completed.
/// Do not ask IEM for every missing year in the chart.
fn archived_forecast_target(
    feeds: &StationFeeds,
    station: &'static Station,
    date: NaiveDate,
    today: NaiveDate,
) -> Option<NaiveDate> {
    let weather = StationWeather {
        station,
        today,
        feeds: Some(feeds),
        online: true,
        older_pending: None,
    };
    if weather.station_history_loading() {
        return None;
    }
    if weather.needs_archived_forecast(date) {
        return Some(date);
    }
    CalendarDay::from(date)
        .in_year(today.year())
        .filter(|&day| today - day <= acis::RECENT_DAYS && weather.needs_archived_forecast(day))
}
