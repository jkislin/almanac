//! Opt-in, station-specific archive requests for 1931–1960.

use super::{FetchResult, Station, StationWeather, WeatherData, acis, noaa};
use crate::archive::{DailyArchive, FIRST_DATE, OLDER_FIRST_DATE};
use chrono::{Datelike, NaiveDate};
use std::{ops::RangeInclusive, sync::mpsc::TryRecvError};

#[cfg(test)]
mod tests;

pub(super) enum OlderArchive {
    Station(DailyArchive),
    Area(acis::AreaArchive),
}

impl OlderArchive {
    fn is_empty(&self) -> bool {
        match self {
            Self::Station(archive) => archive.is_empty(),
            Self::Area(archive) => archive.is_empty(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OlderStatus {
    NotRequested,
    Queued,
    Loading,
    Loaded,
    Empty,
    Failed,
}

impl OlderStatus {
    pub(crate) fn checked(self) -> bool {
        matches!(self, Self::Loaded | Self::Empty)
    }
}

impl<'a> StationWeather<'a> {
    pub(crate) fn older_status(&self) -> OlderStatus {
        if let Some(pending) = self.older_pending {
            return pending;
        }
        let Some(feeds) = self.feeds else {
            return OlderStatus::NotRequested;
        };
        if let Some(archive) = &feeds.older {
            return if archive.is_empty() {
                OlderStatus::Empty
            } else {
                OlderStatus::Loaded
            };
        }
        if feeds.older_failed {
            OlderStatus::Failed
        } else {
            OlderStatus::NotRequested
        }
    }

    pub(crate) fn first_date(&self) -> NaiveDate {
        if self.older_status() == OlderStatus::Loaded {
            OLDER_FIRST_DATE
        } else {
            FIRST_DATE
        }
    }

    pub(super) fn older_station(&self) -> Option<&'a DailyArchive> {
        match self.feeds?.older.as_ref()? {
            OlderArchive::Station(archive) => Some(archive),
            OlderArchive::Area(_) => None,
        }
    }

    pub(super) fn older_area(&self) -> Option<&'a acis::AreaArchive> {
        match self.feeds?.older.as_ref()? {
            OlderArchive::Station(_) => None,
            OlderArchive::Area(archive) => Some(archive),
        }
    }
}

impl WeatherData {
    pub(super) fn pending_older_status(&self, station: &Station) -> Option<OlderStatus> {
        if self
            .older_request
            .as_ref()
            .is_some_and(|(id, _)| *id == station.ghcn_id)
        {
            Some(OlderStatus::Loading)
        } else if self
            .older_queue
            .iter()
            .any(|queued| queued.ghcn_id == station.ghcn_id)
        {
            Some(OlderStatus::Queued)
        } else {
            None
        }
    }

    /// Only an explicit baseline selection queues a job; both older baselines share the result.
    pub(crate) fn request_older(&mut self, station: &'static Station) {
        if self
            .stations
            .get(station.ghcn_id)
            .is_some_and(|feeds| feeds.older.is_some())
            || self.pending_older_status(station).is_some()
        {
            return;
        }
        self.older_queue.push_back(station);
    }

    /// Run one opt-in job at a time, even when the user switches cities before it completes.
    pub(crate) fn advance_older(&mut self, wake: impl FnOnce() + Clone + Send + 'static) {
        self.collect_older();
        while self.older_request.is_none() {
            let Some(station) = self.older_queue.pop_front() else {
                break;
            };
            self.start_older(station, wake.clone());
        }
    }

    fn start_older(&mut self, station: &'static Station, wake: impl FnOnce() + Send + 'static) {
        let feeds = self.stations.entry(station.ghcn_id).or_default();
        let Some(agent) = self.agent.clone() else {
            feeds.older_failed = true;
            return;
        };
        feeds.older_failed = false;
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("older weather archive".into())
            .spawn(move || {
                let result = match fetch(&agent, station) {
                    Ok(archive) => Some(archive),
                    Err(error) => {
                        eprintln!("Alnomac older archive for {}: {error}", station.name);
                        None
                    }
                };
                let _ = sender.send(result);
                wake();
            });
        if worker.is_ok() {
            self.older_request = Some((station.ghcn_id, receiver));
        } else {
            feeds.older_failed = true;
        }
    }

    fn collect_older(&mut self) {
        let Some((station, receiver)) = &self.older_request else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let feeds = self.stations.entry(station).or_default();
        feeds.older_failed = result.is_none();
        feeds.older = result;
        self.older_request = None;
    }

    #[cfg(test)]
    pub(crate) fn load_older_fixture(&mut self, station: &Station, archive: DailyArchive) {
        self.stations.entry(station.ghcn_id).or_default().older =
            Some(OlderArchive::Station(archive));
    }
}

/// At most three sequential requests, each limited to ten calendar years.
fn blocks() -> impl Iterator<Item = RangeInclusive<NaiveDate>> {
    (OLDER_FIRST_DATE.year()..FIRST_DATE.year())
        .step_by(10)
        .map(|year| {
            NaiveDate::from_ymd_opt(year, 1, 1).expect("valid archive start")
                ..=NaiveDate::from_ymd_opt((year + 9).min(FIRST_DATE.year() - 1), 12, 31)
                    .expect("valid archive end")
        })
}

fn fetch(agent: &ureq::Agent, station: &Station) -> FetchResult<OlderArchive> {
    if let Some(series) = station.threadex {
        let mut archive = acis::AreaArchive::new();
        for dates in blocks() {
            archive.extend(acis::fetch_area_range(agent, series, dates)?);
        }
        Ok(OlderArchive::Area(archive))
    } else {
        let mut archive = DailyArchive::new();
        for dates in blocks() {
            archive.extend(noaa::fetch_range(agent, station, dates)?);
        }
        Ok(OlderArchive::Station(archive))
    }
}
