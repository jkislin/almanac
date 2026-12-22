//! Direct requests to NOAA and NWS, with a small in-memory cache for the pilot stations.
//!
//! The UI calls `refresh` for the open city. Each due request runs off the UI thread and only
//! writes to that station's result slot. No request is made from the demo archive or Home.

mod noaa;
mod nws;
#[cfg(test)]
mod tests;

pub(crate) use nws::observation_url;

use crate::{archive::DailyArchive, catalog::Station};
use chrono::{DateTime, NaiveDate, Utc};
use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const ARCHIVE_REFRESH: chrono::TimeDelta = chrono::TimeDelta::hours(24);
const OBSERVATION_REFRESH: chrono::TimeDelta = chrono::TimeDelta::minutes(15);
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
    current: Feed<Observation>,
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
        station: &'static Station,
        today: NaiveDate,
        show_current: bool,
        now: DateTime<Utc>,
        wake: impl FnOnce() + Clone + Send + 'static,
    ) {
        let Some(agent) = &self.agent else { return };
        let feeds = self.stations.entry(station.city_id).or_default();
        if let Some(yesterday) = today.pred_opt() {
            let agent = agent.clone();
            feeds
                .archive
                .refresh(now, ARCHIVE_REFRESH, wake.clone(), move || {
                    noaa::fetch(&agent, station, yesterday)
                });
        }
        if show_current {
            let agent = agent.clone();
            feeds
                .current
                .refresh(now, OBSERVATION_REFRESH, wake, move || {
                    nws::fetch(&agent, station)
                });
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
}
