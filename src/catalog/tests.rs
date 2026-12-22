use super::*;
use chrono::{Offset, TimeZone};
use std::collections::HashSet;

#[test]
fn catalog_has_unique_ids() {
    let ids: HashSet<_> = PLACES.iter().map(|place| place.id).collect();
    assert_eq!(ids.len(), PLACES.len());
}

#[test]
fn every_row_in_the_table_is_plausible() {
    // Catches typos in the hand-typed table: a wrong sign, a misplaced decimal point, or a time
    // zone that doesn't fit the longitude (a city's clock is rarely hours away from the sun's).
    let january = Utc.with_ymd_and_hms(2026, 1, 15, 12, 0, 0).unwrap();
    for place in PLACES {
        let name = place.qualified_name();
        assert!((-90.0..=90.0).contains(&place.latitude), "{name}: latitude");
        assert!(
            (-180.0..=180.0).contains(&place.longitude),
            "{name}: longitude"
        );

        let offset = january.with_timezone(&place.time_zone).offset().fix();
        let clock_hours = offset.local_minus_utc() as f32 / 3600.0;
        assert!(
            (clock_hours - place.longitude / 15.0).abs() < 3.0,
            "{name}: time zone"
        );

        let climate = place.climate;
        assert!(climate.seasonal_swing_c >= 0.0, "{name}: seasonal swing");
        assert!(climate.daily_range_c > 0.0, "{name}: daily range");
        assert!(
            0.0 < climate.wet_day_chance && climate.wet_day_chance < 1.0,
            "{name}: wet days"
        );
    }
}

#[test]
fn search_handles_aliases_accents_and_ambiguous_names() {
    assert_eq!(search(" nyc ")[0].id, "nyc");
    assert_eq!(search("montreal")[0].city, "Montréal");
    assert_eq!(search("Portland, ME")[0].id, "pwm");
    assert_eq!(search("Saranac Lake, NY")[0].id, "slk");
    assert_eq!(search("Portland").len(), 2);
    assert!(search("Atlantis").is_empty());
}

#[test]
fn search_finds_cities_by_nickname_region_and_country() {
    let ids =
        |query: &str| -> Vec<&'static str> { search(query).iter().map(|place| place.id).collect() };
    assert_eq!(ids("Moscow")[0], "mow");
    assert_eq!(ids("Ushuaia, AR"), ["ush"]);
    assert_eq!(ids("Siberia"), ["ovb", "yks"]);
    assert_eq!(ids("South Africa"), ["cpt", "jnb"]);
    assert_eq!(ids("Congo"), ["fih"]);
}

#[test]
fn an_empty_search_lists_every_city_in_table_order() {
    let everything = search("  ");
    assert_eq!(everything.len(), PLACES.len());
    assert_eq!(everything[0].id, PLACES[0].id);
}

#[test]
fn exact_names_outrank_partial_matches() {
    // "Washington" is both a city (D.C.) and the state Seattle is in.
    assert_eq!(search("Washington")[0].id, "dc");
    assert!(search("Washington").iter().any(|place| place.id == "sea"));
}

#[test]
fn the_start_page_suggests_five_known_cities_in_order() {
    let ids: Vec<_> = featured().map(|place| place.id).collect();
    assert_eq!(ids, ["nyc", "sea", "lon", "syd", "tyo"]);
}

#[test]
fn a_city_uses_its_own_calendar_day() {
    let instant = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    assert_eq!(
        search("Seattle")[0].local_day(instant).to_string(),
        "2026-08-16"
    );
    assert_eq!(
        search("Tokyo")[0].local_day(instant).to_string(),
        "2026-08-17"
    );
}
