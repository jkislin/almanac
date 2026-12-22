//! The pilot's station crosswalk: each city uses the same site for NCEI and NWS data.

pub(crate) struct Station {
    pub(crate) city_id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) ghcn_id: &'static str,
    pub(crate) nws_id: &'static str,
    /// NWS forecast grid at the observing station, verified through the `/points` API.
    pub(crate) forecast_grid: &'static str,
}

pub(super) const PILOT_STATIONS: &[Station] = &[
    Station {
        city_id: "nyc",
        name: "Central Park",
        ghcn_id: "USW00094728",
        nws_id: "KNYC",
        forecast_grid: "OKX/34,45",
    },
    Station {
        city_id: "sea",
        name: "Seattle–Tacoma International Airport",
        ghcn_id: "USW00024233",
        nws_id: "KSEA",
        forecast_grid: "SEW/124,60",
    },
    Station {
        city_id: "san",
        name: "San Diego International Airport",
        ghcn_id: "USW00023188",
        nws_id: "KSAN",
        forecast_grid: "SGX/56,15",
    },
    Station {
        city_id: "ord",
        name: "Chicago O’Hare International Airport",
        ghcn_id: "USW00094846",
        nws_id: "KORD",
        forecast_grid: "LOT/65,76",
    },
    Station {
        city_id: "mia",
        name: "Miami International Airport",
        ghcn_id: "USW00012839",
        nws_id: "KMIA",
        forecast_grid: "MFL/105,51",
    },
];
