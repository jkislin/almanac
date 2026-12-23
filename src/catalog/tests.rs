use super::*;
use chrono::{Offset, TimeZone};
use std::collections::HashSet;
use DataMode::{Demo, Real};

fn search_demo(query: &str) -> Vec<&'static Place> {
    search(query, Demo)
}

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
    assert_eq!(search_demo(" nyc ")[0].id, "nyc");
    assert_eq!(search_demo("montreal")[0].city, "Montréal");
    assert_eq!(search_demo("Portland, ME")[0].id, "pwm");
    assert_eq!(search_demo("Saranac Lake, NY")[0].id, "slk");
    assert_eq!(search_demo("Portland").len(), 2);
    assert!(search_demo("Atlantis").is_empty());
}

#[test]
fn search_normalizes_separators_and_keeps_catalog_order_for_ties() {
    assert_eq!(
        normalize(" • MONTRE\u{301}AL,,\t  Québec — "),
        "montreal quebec"
    );
    let portlands: Vec<_> = search_demo("— Portland —")
        .iter()
        .map(|place| place.id)
        .collect();
    assert_eq!(
        portlands,
        PLACES
            .iter()
            .filter(|place| place.city == "Portland")
            .map(|place| place.id)
            .collect::<Vec<_>>()
    );
    assert_eq!(search_demo("...!").len(), PLACES.len());
}
#[test]
fn search_finds_cities_by_nickname_region_and_country() {
    let ids = |query: &str| -> Vec<&'static str> {
        search_demo(query).iter().map(|place| place.id).collect()
    };
    assert_eq!(ids("Moscow")[0], "mow");
    assert_eq!(ids("Ushuaia, AR"), ["ush"]);
    assert_eq!(ids("Siberia"), ["ovb", "yks"]);
    assert_eq!(ids("South Africa"), ["cpt", "jnb"]);
    assert_eq!(ids("Congo"), ["fih"]);
}

#[test]
fn an_empty_search_lists_every_demo_city_in_table_order() {
    let everything = search_demo("  ");
    assert_eq!(everything.len(), PLACES.len());
    assert_eq!(everything[0].id, PLACES[0].id);
}

#[test]
fn exact_names_outrank_partial_matches() {
    // "Washington" is both a city (D.C.) and the state Seattle is in.
    assert_eq!(search_demo("Washington")[0].id, "dc");
    assert!(search_demo("Washington")
        .iter()
        .any(|place| place.id == "sea"));
}

#[test]
fn the_demo_start_page_suggests_five_known_cities_in_order() {
    let ids: Vec<_> = featured(Demo).into_iter().map(|place| place.id).collect();
    assert_eq!(ids, ["nyc", "sea", "lon", "syd", "tyo"]);
}

#[test]
fn real_mode_searches_and_suggests_only_the_six_pilot_cities() {
    let pilot = [
        "New York",
        "Seattle",
        "San Diego",
        "Chicago",
        "Miami",
        "Saranac Lake",
    ];
    assert_eq!(
        featured(Real)
            .into_iter()
            .map(|place| place.city)
            .collect::<Vec<_>>(),
        pilot
    );
    assert_eq!(search("", Real).len(), pilot.len());
    for city in pilot {
        assert_eq!(search(city, Real)[0].city, city);
        assert_eq!(search_demo(city)[0].city, city);
    }
    assert!(search("Tokyo", Real).is_empty());
    assert!(search("Boston", Real).is_empty());
}

#[test]
fn a_city_uses_its_own_calendar_day() {
    let instant = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    assert_eq!(
        search_demo("Seattle")[0].local_day(instant).to_string(),
        "2026-08-16"
    );
    assert_eq!(
        search_demo("Tokyo")[0].local_day(instant).to_string(),
        "2026-08-17"
    );
}
