//! Provider identifiers for a city's station, with optional earlier area records.

use crate::archive::FIRST_DATE;
use chrono::NaiveDate;

#[derive(Clone, Copy)]
pub(crate) struct ThreadExSeries {
    pub(crate) id: &'static str,
    /// From this date on, use the primary station instead of the area series.
    pub(crate) station_start: NaiveDate,
}

pub(crate) struct Station {
    pub(crate) name: &'static str,
    pub(crate) ghcn_id: &'static str,
    pub(crate) nws_id: &'static str,
    /// NWS forecast grid at the observing station, verified through the `/points` API.
    pub(crate) forecast_grid: &'static str,
    pub(crate) threadex: Option<ThreadExSeries>,
}

impl Station {
    pub(crate) fn archive_start(&self) -> NaiveDate {
        self.threadex
            .map_or(FIRST_DATE, |series| series.station_start)
    }
}
