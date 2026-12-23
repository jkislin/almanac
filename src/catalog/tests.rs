use super::*;
use chrono::{Offset, TimeZone};
use std::collections::HashSet;

fn ids(query: &str) -> Vec<&'static str> {
    search(query).into_iter().map(|place| place.id).collect()
}

#[test]
fn catalog_has_unique_city_and_station_ids() {
    let cities: HashSet<_> = PLACES.iter().map(|place| place.id).collect();
    let stations: HashSet<_> = PLACES.iter().map(|place| place.station.ghcn_id).collect();
    assert_eq!(cities.len(), PLACES.len());
    assert_eq!(stations.len(), PLACES.len());
}

#[test]
fn every_location_has_plausible_coordinates_and_time_zone() {
    let january = Utc.with_ymd_and_hms(2026, 1, 15, 12, 0, 0).unwrap();
    for place in PLACES {
        assert!(
            (-90.0..=90.0).contains(&place.latitude),
            "{} latitude",
            place.city
        );
        assert!(
            (-180.0..=180.0).contains(&place.longitude),
            "{} longitude",
            place.city
        );
        let offset = place.local_time(january).offset().fix();
        let clock_hours = offset.local_minus_utc() as f32 / 3600.0;
        assert!(
            (clock_hours - place.longitude / 15.0).abs() < 3.0,
            "{} time zone",
            place.city
        );
    }
}

#[test]
fn search_handles_aliases_accents_regions_and_punctuation() {
    assert_eq!(ids(" nyc "), ["nyc"]);
    assert_eq!(ids("Míami"), ["mia"]);
    assert_eq!(ids("San Diego, CA"), ["san"]);
    assert_eq!(ids("Saranac Lake, NY"), ["slk"]);
    assert_eq!(ids("Adirondacks"), ["slk"]);
    assert_eq!(ids("…?!"), ids(""));
}

#[test]
fn search_puts_exact_names_first_and_keeps_catalog_order_for_ties() {
    assert_eq!(ids("New York"), ["nyc", "slk"]);
    assert_eq!(ids("USA"), ids(""));
}

#[test]
fn only_the_six_supported_cities_are_searchable() {
    assert_eq!(ids(""), ["nyc", "sea", "san", "ord", "mia", "slk"]);
    for city in ["Tokyo", "Boston", "Atlantis"] {
        assert!(search(city).is_empty());
    }
}

#[test]
fn a_city_uses_its_own_calendar_day() {
    let instant = Utc.with_ymd_and_hms(2026, 8, 17, 5, 0, 0).unwrap();
    assert_eq!(
        search("Seattle")[0].local_day(instant).to_string(),
        "2026-08-16"
    );
    assert_eq!(
        search("New York")[0].local_day(instant).to_string(),
        "2026-08-17"
    );
}
