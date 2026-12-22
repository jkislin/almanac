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
pub(crate) use forecast::{forecast_url, Forecast, ForecastDay, FORECAST_DAYS};
pub(crate) use nws::observation_url;

use crate::{
    archive::{DailyArchive, DailySource, Weather},
    catalog::{Place, Station},
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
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
    pub(crate) fn observed(self, date: NaiveDate) -> Option<(Weather, DailySource)> {
        self.noaa
            .and_then(|rows| rows.get(&date))
            .copied()
            .map(|weather| (weather, DailySource::Noaa))
            .or_else(|| {
                self.acis
                    .and_then(|rows| rows.get(&date))
                    .copied()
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
        if let Some(pending) = &self.pending {
            match pending.try_recv() {
                Ok(Some(value)) => {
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
    /// Only keep a request/result for the current historical lookup at this station.
    archived_forecast: Option<(NaiveDate, Feed<Option<ArchivedForecast>>)>,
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
        if date >= today {
            let agent = agent.clone();
            let zone = place.time_zone();
            feeds
                .forecast
                .refresh(now, FORECAST_REFRESH, wake, move || {
                    forecast::fetch(&agent, station, zone)
                });
        } else if archived_forecast::supports(date) {
            // Wait for observed feeds before requesting a fallback. Avoid fetching an archived
            // run for every date as someone browses the observed history.
            let archive = feeds.archive.status();
            let recent = feeds.recent.status();
            let reports = DailyReports {
                noaa: archive.value(),
                acis: recent.value(),
            };
            if reports.observed(date).is_none()
                && !matches!(archive, Status::Loading)
                && !matches!(recent, Status::Loading)
            {
                refresh_archived_forecast(
                    feeds,
                    date,
                    now,
                    agent,
                    station,
                    place.time_zone(),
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

    pub(crate) fn forecast(&self, station: &Station) -> Status<'_, Forecast> {
        self.stations
            .get(station.city_id)
            .map_or_else(|| self.initial_status(), |feeds| feeds.forecast.status())
    }

    pub(crate) fn archived_forecast(
        &self,
        station: &Station,
        date: NaiveDate,
    ) -> Status<'_, ArchivedForecast> {
        if !archived_forecast::supports(date) {
            return Status::Unavailable;
        }
        let cached = self
            .stations
            .get(station.city_id)
            .and_then(|feeds| feeds.archived_forecast.as_ref());
        let Some((_, feed)) = cached.filter(|(requested, _)| *requested == date) else {
            return self.initial_status();
        };
        match feed.status() {
            Status::Ready {
                value: Some(value),
                refresh_failed,
            } => Status::Ready {
                value,
                refresh_failed,
            },
            Status::Loading => Status::Loading,
            _ => Status::Unavailable,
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
            .archived_forecast = Some((
            date,
            Feed {
                value: Some(forecast),
                ..Feed::default()
            },
        ));
    }
}

fn refresh_archived_forecast(
    feeds: &mut StationFeeds,
    date: NaiveDate,
    now: DateTime<Utc>,
    agent: &ureq::Agent,
    station: &'static Station,
    zone: chrono_tz::Tz,
    wake: impl FnOnce() + Send + 'static,
) {
    if let Some((requested, previous)) = &mut feeds.archived_forecast {
        if *requested != date {
            // An obsolete request can finish, but its result must never appear on today's view.
            // Keep at most one network request in flight here even when dates change quickly.
            if let Some(pending) = &previous.pending {
                if matches!(pending.try_recv(), Err(TryRecvError::Empty)) {
                    return;
                }
            }
            feeds.archived_forecast = None;
        }
    }
    let (_, feed) = feeds
        .archived_forecast
        .get_or_insert_with(|| (date, Feed::default()));
    let agent = agent.clone();
    feed.refresh(now, ARCHIVED_FORECAST_REFRESH, wake, move || {
        archived_forecast::fetch(&agent, station, date, zone)
    });
}
