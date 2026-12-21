use super::*;
use chrono::TimeZone;
use std::collections::HashSet;

#[test]
fn catalog_has_unique_ids() {
    let ids: HashSet<_> = PLACES.iter().map(|place| place.id).collect();
    assert_eq!(ids.len(), PLACES.len());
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
