//! The built-in demo cities and the search over them.
//!
//! This is a small searchable set of locations, not a geocoding service. Each city's climate
//! numbers are illustrative inputs to the simulated weather, not measurements.

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::{Africa, America, Asia, Australia, Europe, Pacific, Tz};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[cfg(test)]
mod tests;

/// The numbers that shape a city's simulated weather.
#[derive(Clone, Copy)]
pub struct Climate {
    /// Typical daily high at the annual average, in °C.
    pub mean_high_c: f64,
    /// How far the typical high rises and falls over the year, in °C.
    pub seasonal_swing_c: f64,
    /// Typical gap between a day's high and low, in °C.
    pub daily_range_c: f64,
    /// Chance (0–1) that a day has precipitation.
    pub wet_day_chance: f64,
}

#[derive(Clone, Copy)]
pub struct Place {
    pub id: &'static str,
    pub city: &'static str,
    pub region: &'static str,
    pub country: &'static str,
    pub lat: f32,
    pub lon: f32,
    pub zone: Tz,
    pub climate: Climate,
    /// Other names to search by, separated by `|`.
    aliases: &'static str,
}

impl Place {
    /// The calendar date it is here at the instant `now`.
    pub fn local_day(&self, now: DateTime<Utc>) -> NaiveDate {
        now.with_timezone(&self.zone).date_naive()
    }

    /// The region and country, or just the country when there is no region.
    pub fn area(&self) -> String {
        if self.region.is_empty() {
            self.country.to_owned()
        } else {
            format!("{}, {}", self.region, self.country)
        }
    }

    /// For example "Seattle, Washington, United States".
    pub fn qualified_name(&self) -> String {
        format!("{}, {}", self.city, self.area())
    }
}

macro_rules! place {
    ($id:literal, $city:literal, $region:literal, $country:literal, $aliases:literal;
        $lat:expr, $lon:expr, $zone:expr;
        $high:expr, $swing:expr, $range:expr, $wet:expr) => {
        Place {
            id: $id,
            city: $city,
            region: $region,
            country: $country,
            lat: $lat,
            lon: $lon,
            zone: $zone,
            climate: Climate {
                mean_high_c: $high,
                seasonal_swing_c: $swing,
                daily_range_c: $range,
                wet_day_chance: $wet,
            },
            aliases: $aliases,
        }
    };
}

// One city per line:
//   id, city, region, country, search aliases;
//   latitude, longitude, time zone;
//   typical high, seasonal swing, daily range (all °C), chance of a wet day.
//
// The simulated seasons always peak in midsummer (see archive/demo_weather.rs). Where a city's
// real warm season falls at another time of year (Dakar, Addis Ababa, Kinshasa), the swing is
// kept small instead of copying the real one, so the wrong season isn't exaggerated.
#[rustfmt::skip]
pub static PLACES: &[Place] = &[
    place!("nyc", "New York", "New York", "United States", "NYC|NY|Manhattan|Brooklyn|USA"; 40.71, -74.01, America::New_York; 17.0, 12.0, 8.0, 0.30),
    place!("sea", "Seattle", "Washington", "United States", "WA|USA"; 47.61, -122.33, America::Los_Angeles; 15.0, 7.0, 7.0, 0.45),
    place!("lon", "London", "England", "United Kingdom", "UK|Great Britain"; 51.51, -0.13, Europe::London; 15.0, 7.2, 7.1, 0.36),
    place!("syd", "Sydney", "New South Wales", "Australia", "NSW"; -33.87, 151.21, Australia::Sydney; 23.0, 4.5, 8.0, 0.30),
    place!("tyo", "Tokyo", "", "Japan", ""; 35.68, 139.69, Asia::Tokyo; 20.5, 10.1, 7.5, 0.32),
    place!("slk", "Saranac Lake", "New York", "United States", "Saranac Lake NY|Saranac Lake New York|Adirondacks|NY|USA|SLK"; 44.33, -74.13, America::New_York; 11.0, 16.2, 12.0, 0.37),
    place!("sfo", "San Francisco", "California", "United States", "SF|Bay Area|CA|USA"; 37.77, -122.42, America::Los_Angeles; 18.0, 3.5, 6.0, 0.20),
    place!("lax", "Los Angeles", "California", "United States", "LA|CA|USA"; 34.05, -118.24, America::Los_Angeles; 24.0, 5.5, 9.0, 0.13),
    place!("ord", "Chicago", "Illinois", "United States", "IL|USA"; 41.88, -87.63, America::Chicago; 15.5, 15.0, 9.0, 0.32),
    place!("bos", "Boston", "Massachusetts", "United States", "MA|USA"; 42.36, -71.06, America::New_York; 15.0, 13.0, 8.0, 0.31),
    place!("den", "Denver", "Colorado", "United States", "CO|USA"; 39.74, -104.99, America::Denver; 18.1, 14.0, 13.0, 0.22),
    place!("dfw", "Dallas", "Texas", "United States", "TX|USA|Fort Worth"; 32.78, -96.80, America::Chicago; 25.4, 11.0, 11.5, 0.24),
    place!("atl", "Atlanta", "Georgia", "United States", "GA|USA"; 33.75, -84.39, America::New_York; 23.0, 10.0, 11.0, 0.31),
    place!("mia", "Miami", "Florida", "United States", "FL|USA"; 25.76, -80.19, America::New_York; 29.0, 3.8, 7.5, 0.39),
    place!("phx", "Phoenix", "Arizona", "United States", "AZ|USA"; 33.45, -112.07, America::Phoenix; 31.2, 11.3, 13.0, 0.10),
    place!("msn", "Madison", "Wisconsin", "United States", "WI|USA"; 43.07, -89.40, America::Chicago; 13.7, 16.2, 10.3, 0.33),
    place!("msp", "Minneapolis", "Minnesota", "United States", "MN|USA|Saint Paul|Twin Cities"; 44.98, -93.27, America::Chicago; 13.2, 18.0, 10.5, 0.30),
    place!("dc", "Washington", "District of Columbia", "United States", "Washington DC|D.C.|DC|USA"; 38.90, -77.04, America::New_York; 19.3, 12.5, 9.5, 0.31),
    place!("pdx", "Portland", "Oregon", "United States", "OR|USA"; 45.52, -122.68, America::Los_Angeles; 17.0, 9.0, 8.0, 0.43),
    place!("pwm", "Portland", "Maine", "United States", "ME|USA"; 43.66, -70.26, America::New_York; 13.2, 14.0, 9.1, 0.33),
    place!("anc", "Anchorage", "Alaska", "United States", "AK|USA"; 61.22, -149.90, America::Anchorage; 7.1, 14.0, 7.7, 0.32),
    place!("hnl", "Honolulu", "Hawaii", "United States", "HI|Oahu|USA"; 21.31, -157.86, Pacific::Honolulu; 29.5, 2.0, 7.5, 0.23),
    place!("yyz", "Toronto", "Ontario", "Canada", "ON"; 43.65, -79.38, America::Toronto; 13.0, 14.6, 8.0, 0.35),
    place!("yvr", "Vancouver", "British Columbia", "Canada", "BC"; 49.28, -123.12, America::Vancouver; 14.2, 7.0, 7.0, 0.46),
    place!("yul", "Montréal", "Québec", "Canada", "Montreal|QC"; 45.50, -73.57, America::Toronto; 12.0, 16.1, 9.0, 0.37),
    place!("mex", "Mexico City", "", "Mexico", "CDMX|Ciudad de México"; 19.43, -99.13, America::Mexico_City; 23.0, 3.0, 11.0, 0.27),
    place!("bog", "Bogotá", "", "Colombia", "Bogota"; 4.71, -74.07, America::Bogota; 19.2, 0.9, 8.0, 0.42),
    place!("lim", "Lima", "", "Peru", ""; -12.05, -77.04, America::Lima; 23.0, 3.5, 6.0, 0.09),
    place!("sao", "São Paulo", "", "Brazil", "Sao Paulo|Brasil"; -23.55, -46.63, America::Sao_Paulo; 25.4, 3.8, 9.0, 0.42),
    place!("bue", "Buenos Aires", "", "Argentina", ""; -34.60, -58.38, America::Argentina::Buenos_Aires; 22.5, 7.7, 8.0, 0.29),
    place!("ush", "Ushuaia", "Tierra del Fuego", "Argentina", ""; -54.80, -68.30, America::Argentina::Ushuaia; 9.4, 4.5, 6.7, 0.42),
    place!("scl", "Santiago", "", "Chile", ""; -33.45, -70.67, America::Santiago; 22.0, 8.0, 12.0, 0.16),
    place!("par", "Paris", "", "France", ""; 48.86, 2.35, Europe::Paris; 16.4, 9.0, 8.0, 0.36),
    place!("ber", "Berlin", "", "Germany", "Deutschland"; 52.52, 13.41, Europe::Berlin; 14.0, 10.9, 8.1, 0.35),
    place!("osl", "Oslo", "", "Norway", ""; 59.91, 10.75, Europe::Oslo; 10.7, 12.8, 8.0, 0.40),
    place!("mad", "Madrid", "", "Spain", "España"; 40.42, -3.70, Europe::Madrid; 20.7, 11.0, 11.0, 0.23),
    place!("rom", "Rome", "", "Italy", "Roma"; 41.90, 12.50, Europe::Rome; 21.2, 8.3, 9.5, 0.29),
    place!("ist", "Istanbul", "", "Türkiye", "Turkey"; 41.01, 28.98, Europe::Istanbul; 18.1, 9.8, 7.5, 0.34),
    place!("mow", "Moscow", "", "Russia", "Moskva"; 55.76, 37.62, Europe::Moscow; 9.5, 14.6, 7.5, 0.40),
    place!("ovb", "Novosibirsk", "Novosibirsk Oblast", "Russia", "Siberia"; 55.01, 82.94, Asia::Novosibirsk; 7.4, 19.0, 10.2, 0.35),
    place!("yks", "Yakutsk", "Sakha Republic", "Russia", "Siberia|Yakutia"; 62.04, 129.68, Asia::Yakutsk; -2.9, 30.0, 10.4, 0.22),
    place!("cai", "Cairo", "", "Egypt", ""; 30.04, 31.24, Africa::Cairo; 28.5, 8.7, 11.7, 0.08),
    place!("nbo", "Nairobi", "", "Kenya", ""; -1.29, 36.82, Africa::Nairobi; 25.0, 2.5, 9.3, 0.29),
    place!("cpt", "Cape Town", "", "South Africa", ""; -33.92, 18.42, Africa::Johannesburg; 22.0, 4.7, 9.0, 0.27),
    place!("lag", "Lagos", "", "Nigeria", ""; 6.52, 3.38, Africa::Lagos; 31.2, 2.0, 6.5, 0.43),
    place!("cmn", "Casablanca", "", "Morocco", ""; 33.57, -7.59, Africa::Casablanca; 22.2, 4.3, 7.3, 0.17),
    place!("dkr", "Dakar", "", "Senegal", ""; 14.72, -17.47, Africa::Dakar; 28.1, 2.0, 6.1, 0.10),
    place!("add", "Addis Ababa", "", "Ethiopia", ""; 9.01, 38.76, Africa::Addis_Ababa; 23.6, 1.0, 13.0, 0.32),
    place!("fih", "Kinshasa", "", "DR Congo", "DRC|Congo|Democratic Republic of the Congo"; -4.32, 15.31, Africa::Kinshasa; 30.9, 1.3, 9.0, 0.33),
    place!("jnb", "Johannesburg", "", "South Africa", "Joburg|Jozi"; -26.20, 28.04, Africa::Johannesburg; 22.4, 4.3, 12.0, 0.24),
    place!("dxb", "Dubai", "", "United Arab Emirates", "UAE"; 25.20, 55.27, Asia::Dubai; 34.0, 8.2, 10.0, 0.07),
    place!("del", "New Delhi", "Delhi", "India", "Delhi"; 28.61, 77.21, Asia::Kolkata; 31.0, 8.5, 10.5, 0.22),
    place!("bom", "Mumbai", "Maharashtra", "India", "Bombay"; 19.08, 72.88, Asia::Kolkata; 32.0, 2.8, 7.5, 0.41),
    place!("sin", "Singapore", "", "Singapore", ""; 1.35, 103.82, Asia::Singapore; 31.5, 1.0, 6.0, 0.55),
    place!("bkk", "Bangkok", "", "Thailand", ""; 13.76, 100.50, Asia::Bangkok; 33.0, 2.1, 7.0, 0.38),
    place!("hkg", "Hong Kong", "", "China", "HK"; 22.32, 114.17, Asia::Hong_Kong; 26.5, 6.1, 6.6, 0.39),
    place!("pek", "Beijing", "", "China", "Peking"; 39.90, 116.41, Asia::Shanghai; 19.2, 15.8, 10.5, 0.20),
    place!("sel", "Seoul", "", "South Korea", "Korea"; 37.57, 126.98, Asia::Seoul; 17.3, 13.4, 9.6, 0.29),
    place!("mel", "Melbourne", "Victoria", "Australia", "VIC"; -37.81, 144.96, Australia::Melbourne; 20.2, 6.0, 8.0, 0.35),
    place!("per", "Perth", "Western Australia", "Australia", "WA"; -31.95, 115.86, Australia::Perth; 24.6, 7.4, 9.5, 0.22),
    place!("akl", "Auckland", "", "New Zealand", "NZ"; -36.85, 174.76, Pacific::Auckland; 19.3, 4.2, 7.0, 0.43),
];

/// The cities offered as one-click suggestions on the start page.
const FEATURED_IDS: [&str; 5] = ["nyc", "sea", "lon", "syd", "tyo"];

pub fn featured() -> impl Iterator<Item = &'static Place> {
    FEATURED_IDS
        .iter()
        .filter_map(|id| PLACES.iter().find(|place| place.id == *id))
}

/// Lowercase, accent-free words separated by single spaces, so "Montréal, QC" becomes "montreal qc".
fn normalize(text: &str) -> String {
    let plain: String = text
        .nfd()
        .filter(|&character| !is_combining_mark(character))
        .flat_map(char::to_lowercase)
        .map(|character| {
            if character.is_alphanumeric() {
                character
            } else {
                ' '
            }
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How well a city matches a search, best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Relevance {
    ExactName,
    Alias,
    NamePrefix,
    ContainsAllWords,
}

/// `query` must already be normalized.
fn relevance(place: &Place, query: &str) -> Option<Relevance> {
    let city = normalize(place.city);
    let full_name = normalize(&place.qualified_name());
    if city == query || full_name == query {
        return Some(Relevance::ExactName);
    }
    if place
        .aliases
        .split('|')
        .any(|alias| normalize(alias) == query)
    {
        return Some(Relevance::Alias);
    }
    if city.starts_with(query) || full_name.starts_with(query) {
        return Some(Relevance::NamePrefix);
    }
    let aliases = normalize(place.aliases);
    let contains_all_words = query
        .split_whitespace()
        .all(|word| full_name.contains(word) || aliases.contains(word));
    contains_all_words.then_some(Relevance::ContainsAllWords)
}

/// Cities matching `query`, best match first; every city for an empty query.
pub fn search(query: &str) -> Vec<&'static Place> {
    let query = normalize(query);
    if query.is_empty() {
        return PLACES.iter().collect();
    }
    let mut matches: Vec<_> = PLACES
        .iter()
        .filter_map(|place| Some((relevance(place, &query)?, place)))
        .collect();
    // The sort is stable, so equally relevant cities keep their order in the table.
    matches.sort_by_key(|&(relevance, _)| relevance);
    matches.into_iter().map(|(_, place)| place).collect()
}
