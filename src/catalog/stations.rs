//! The pilot's station crosswalk, with an explicit historical handoff for Saranac Lake.

use crate::archive::FIRST_DATE;
use chrono::NaiveDate;

#[derive(Clone, Copy)]
pub(crate) struct ThreadExSeries {
    pub(crate) id: &'static str,
    /// From this date on, use the primary station instead of the area series.
    pub(crate) station_start: NaiveDate,
}

pub(crate) struct Station {
    pub(crate) city_id: &'static str,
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

pub(super) const PILOT_STATIONS: &[Station] = &[
    Station {
        city_id: "nyc",
        name: "Central Park",
        ghcn_id: "USW00094728",
        nws_id: "KNYC",
        forecast_grid: "OKX/34,45",
        threadex: None,
    },
    Station {
        city_id: "sea",
        name: "Seattle–Tacoma International Airport",
        ghcn_id: "USW00024233",
        nws_id: "KSEA",
        forecast_grid: "SEW/124,60",
        threadex: None,
    },
    Station {
        city_id: "san",
        name: "San Diego International Airport",
        ghcn_id: "USW00023188",
        nws_id: "KSAN",
        forecast_grid: "SGX/56,15",
        threadex: None,
    },
    Station {
        city_id: "ord",
        name: "Chicago O’Hare International Airport",
        ghcn_id: "USW00094846",
        nws_id: "KORD",
        forecast_grid: "LOT/65,76",
        threadex: None,
    },
    Station {
        city_id: "mia",
        name: "Miami International Airport",
        ghcn_id: "USW00012839",
        nws_id: "KMIA",
        forecast_grid: "MFL/105,51",
        threadex: None,
    },
    Station {
        city_id: "slk",
        name: "Adirondack Regional Airport",
        ghcn_id: "USW00094740",
        nws_id: "KSLK",
        forecast_grid: "BTV/57,47",
        threadex: Some(ThreadExSeries {
            id: "SLKthr 9",
            station_start: match NaiveDate::from_ymd_opt(1998, 6, 6) {
                Some(date) => date,
                None => panic!("invalid Saranac Lake airport start date"),
            },
        }),
    },
];
