use super::*;
use crate::catalog;
use chrono::{Duration, TimeZone};

fn place(name: &str) -> &'static Place {
    catalog::search(name)[0]
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn opening_a_city_starts_on_its_today_then_year_navigation_is_independent() {
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    let mut seattle = Selection::open(place("Seattle"), now).unwrap();
    assert_eq!(seattle.date(), date(2026, 8, 16));

    seattle.set_date(date(2016, 8, 16));
    assert_eq!(seattle.date(), date(2016, 8, 16));
    seattle.refresh_today(now + Duration::days(1));
    assert_eq!(seattle.date(), date(2016, 8, 16));

    let tokyo = Selection::open(place("Tokyo"), now).unwrap();
    assert_eq!(tokyo.date(), date(2026, 8, 17));
}

#[test]
fn today_follows_local_midnight_without_changing_historical_selections() {
    let now = Utc.with_ymd_and_hms(2026, 12, 31, 23, 59, 0).unwrap();
    let mut selection = Selection::open(place("London"), now).unwrap();
    selection.refresh_today(now + Duration::minutes(2));
    assert_eq!(selection.date(), date(2027, 1, 1));
    assert_eq!(selection.history().instances()[0].date, selection.date());
    assert_eq!(
        selection.history().instances().last().unwrap().date,
        date(FIRST_YEAR, 1, 1)
    );
}

#[test]
fn the_selected_instance_always_matches_the_selected_date() {
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    let mut selection = Selection::open(place("Seattle"), now).unwrap();
    for next in [
        date(2016, 8, 16),
        date(2016, 2, 29),
        date(2024, 2, 29),
        date(1980, 8, 16),
    ] {
        selection.set_date(next);
        assert_eq!(selection.instance().date, selection.date());
        assert_eq!(selection.history().in_year(next.year()).unwrap().date, next);
    }
}

#[test]
fn dates_outside_the_archive_are_ignored() {
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    let mut selection = Selection::open(place("Seattle"), now).unwrap();
    selection.set_date(date(2026, 8, 17)); // tomorrow, in Seattle
    selection.set_date(date(1979, 8, 16)); // before the archive begins
    assert_eq!(selection.date(), date(2026, 8, 16));
}
