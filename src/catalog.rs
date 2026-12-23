//! The built-in cities and the search over them.
//!
//! This is a small searchable set of locations with verified weather stations, not a geocoder.

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use std::sync::LazyLock;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

mod places;
mod stations;
#[cfg(test)]
mod tests;

pub(crate) use places::PLACES;
pub(crate) use stations::{Station, ThreadExSeries};

/// A city with its map coordinates, local time zone, and source station.
pub(crate) struct Place {
    pub(crate) id: &'static str,
    pub(crate) city: &'static str,
    region: &'static str,
    country: &'static str,
    /// Additional names and abbreviations to match in search.
    aliases: &'static [&'static str],
    pub(crate) latitude: f32,
    pub(crate) longitude: f32,
    time_zone: Tz,
    pub(crate) station: Station,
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

    /// The region and country.
    pub(crate) fn area(&self) -> String {
        format!("{}, {}", self.region, self.country)
    }

    /// For example "Seattle, Washington, United States".
    pub(crate) fn qualified_name(&self) -> String {
        format!("{}, {}, {}", self.city, self.region, self.country)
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

/// Cities matching `query`, best match first; all supported cities for an empty query.
pub(crate) fn search(query: &str) -> Vec<&'static Place> {
    let query = normalize(query);
    if query.is_empty() {
        return PLACES.iter().collect();
    }
    let mut ranked_matches: Vec<_> = SEARCH_INDEX
        .iter()
        .filter_map(|entry| relevance(entry, &query).map(|rank| (rank, entry.place)))
        .collect();
    // The sort is stable, so equally relevant cities keep their order in the table.
    ranked_matches.sort_by_key(|&(rank, _)| rank);
    ranked_matches.into_iter().map(|(_, place)| place).collect()
}
