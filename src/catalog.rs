//! The built-in cities and the search over them.
//!
//! This is a small searchable set of locations, not a geocoding service. Each city's climate
//! numbers are illustrative inputs to the simulated weather, not measurements.

use crate::archive::DataMode;
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use std::sync::LazyLock;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

mod places;
mod stations;
#[cfg(test)]
mod tests;

pub(crate) use places::PLACES;
use stations::PILOT_STATIONS;
pub(crate) use stations::{Station, ThreadExSeries};

/// The numbers that shape a city's simulated weather.
#[derive(Clone, Copy)]
pub(crate) struct Climate {
    /// Typical daily high at the annual average, in °C.
    pub(crate) mean_high_c: f64,
    /// How far the typical high rises and falls over the year, in °C.
    pub(crate) seasonal_swing_c: f64,
    /// Typical gap between a day's high and low, in °C.
    pub(crate) daily_range_c: f64,
    /// Chance (0–1) that a day has precipitation.
    pub(crate) wet_day_chance: f64,
}

/// A city with its map coordinates, local time zone, and demo weather inputs.
pub(crate) struct Place {
    /// Stable identifier. Changing it changes the city's simulated weather.
    pub(crate) id: &'static str,
    pub(crate) city: &'static str,
    /// The state, province, or other region shown with the city name, if useful.
    region: Option<&'static str>,
    pub(crate) country: &'static str,
    /// Additional names and abbreviations to match in search.
    aliases: &'static [&'static str],
    pub(crate) latitude: f32,
    pub(crate) longitude: f32,
    time_zone: Tz,
    pub(crate) climate: Climate,
}

impl Place {
    pub(crate) fn time_zone(&self) -> Tz {
        self.time_zone
    }

    pub(crate) fn local_time(&self, now: DateTime<Utc>) -> DateTime<Tz> {
        now.with_timezone(&self.time_zone)
    }

    /// The calendar date it is here at the instant `now`.
    pub(crate) fn local_day(&self, now: DateTime<Utc>) -> NaiveDate {
        self.local_time(now).date_naive()
    }

    pub(crate) fn station(&self) -> Option<&'static Station> {
        PILOT_STATIONS
            .iter()
            .find(|station| station.city_id == self.id)
    }

    /// The region and country, or just the country when there is no region.
    pub(crate) fn area(&self) -> String {
        match self.region {
            Some(region) => format!("{region}, {}", self.country),
            None => self.country.to_owned(),
        }
    }

    /// For example "Seattle, Washington, United States".
    pub(crate) fn qualified_name(&self) -> String {
        format!("{}, {}", self.city, self.area())
    }
}

const FEATURED_IDS: [&str; 5] = ["nyc", "sea", "lon", "syd", "tyo"];

pub(crate) fn includes(mode: DataMode, place: &Place) -> bool {
    mode == DataMode::Demo || place.station().is_some()
}

pub(crate) fn cities(mode: DataMode) -> impl Iterator<Item = &'static Place> {
    PLACES.iter().filter(move |place| includes(mode, place))
}

/// Home suggests the entire real-data pilot, or a few cities from the demo catalog.
pub(crate) fn featured(mode: DataMode) -> Vec<&'static Place> {
    let place_by_id = |id| PLACES.iter().find(|place| place.id == id);
    match mode {
        DataMode::Real => PILOT_STATIONS
            .iter()
            .filter_map(|station| place_by_id(station.city_id))
            .collect(),
        DataMode::Demo => FEATURED_IDS.into_iter().filter_map(place_by_id).collect(),
    }
}

/// Makes search ignore case, accents, and punctuation: "Montréal, QC" becomes
/// "montreal qc".
fn normalize(text: &str) -> String {
    let mut normalized = String::new();
    let mut needs_space = false;
    for character in text
        .nfd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(char::to_lowercase)
    {
        if character.is_alphanumeric() {
            if needs_space {
                normalized.push(' ');
                needs_space = false;
            }
            normalized.push(character);
        } else {
            needs_space = !normalized.is_empty();
        }
    }
    normalized
}

/// City names and aliases are immutable. Index them once, not every time the popup repaints.
struct SearchEntry {
    place: &'static Place,
    city: String,
    full_name: String,
    aliases: Vec<String>,
}

static SEARCH_INDEX: LazyLock<Vec<SearchEntry>> = LazyLock::new(|| {
    PLACES
        .iter()
        .map(|place| SearchEntry {
            place,
            city: normalize(place.city),
            full_name: normalize(&place.qualified_name()),
            aliases: place.aliases.iter().map(|alias| normalize(alias)).collect(),
        })
        .collect()
});

/// How well a city matches a search, best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Relevance {
    ExactName,
    Alias,
    NamePrefix,
    ContainsAllWords,
}

/// `query` must already be normalized.
fn relevance(entry: &SearchEntry, query: &str) -> Option<Relevance> {
    if entry.city == query || entry.full_name == query {
        return Some(Relevance::ExactName);
    }
    if entry.aliases.iter().any(|alias| alias == query) {
        return Some(Relevance::Alias);
    }
    if entry.city.starts_with(query) || entry.full_name.starts_with(query) {
        return Some(Relevance::NamePrefix);
    }
    let contains_all_words = query.split_whitespace().all(|word| {
        entry.full_name.contains(word) || entry.aliases.iter().any(|alias| alias.contains(word))
    });
    contains_all_words.then_some(Relevance::ContainsAllWords)
}

/// Cities matching `query` in this mode, best match first; every eligible city for an empty query.
pub(crate) fn search(query: &str, mode: DataMode) -> Vec<&'static Place> {
    let query = normalize(query);
    if query.is_empty() {
        return cities(mode).collect();
    }
    let mut ranked_matches: Vec<_> = SEARCH_INDEX
        .iter()
        .filter(|entry| includes(mode, entry.place))
        .filter_map(|entry| relevance(entry, &query).map(|rank| (rank, entry.place)))
        .collect();
    // The sort is stable, so equally relevant cities keep their order in the table.
    ranked_matches.sort_by_key(|&(rank, _)| rank);
    ranked_matches.into_iter().map(|(_, place)| place).collect()
}
