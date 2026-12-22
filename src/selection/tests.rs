use super::*;
use crate::catalog;
use chrono::{Duration, TimeZone};
use DataMode::Demo;

fn place(name: &str) -> &'static Place {
    catalog::search(name, Demo)[0]
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn opening_a_city_starts_on_its_today_then_year_navigation_is_independent() {
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    let mut seattle = Selection::open(place("Seattle"), now, Demo);
    assert_eq!(seattle.date(), date(2026, 8, 16));

    seattle.set_date(date(2016, 8, 16), Demo);
    assert_eq!(seattle.date(), date(2016, 8, 16));
    seattle.refresh_today(now + Duration::days(1), Demo);
    assert_eq!(seattle.date(), date(2016, 8, 16));

    let tokyo = Selection::open(place("Tokyo"), now, Demo);
    assert_eq!(tokyo.date(), date(2026, 8, 17));
}

#[test]
fn today_follows_local_midnight_without_changing_historical_selections() {
    let now = Utc.with_ymd_and_hms(2026, 12, 31, 23, 59, 0).unwrap();
    let mut selection = Selection::open(place("London"), now, Demo);
    selection.refresh_today(now + Duration::minutes(2), Demo);
    assert_eq!(selection.date(), date(2027, 1, 1));
    let instances = selection.demo_day().unwrap().history.instances();
    assert_eq!(instances[0].date, selection.date());
    assert_eq!(instances.last().unwrap().date, date(FIRST_YEAR, 1, 1));
}

#[test]
fn the_selected_instance_always_matches_the_selected_date() {
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    let mut selection = Selection::open(place("Seattle"), now, Demo);
    for next in [
        date(2016, 8, 16),
        date(2016, 2, 29),
        date(2024, 2, 29),
        date(1980, 8, 16),
    ] {
        selection.set_date(next, Demo);
        let day = selection.demo_day().unwrap();
        assert_eq!(day.instance().unwrap().date, selection.date());
        assert_eq!(day.history.in_year(next.year()).unwrap().date, next);
    }
}

#[test]
fn dates_outside_the_archive_are_ignored() {
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    let mut selection = Selection::open(place("Seattle"), now, Demo);
    selection.set_date(date(2026, 8, 17), Demo); // tomorrow, in Seattle
    selection.set_date(date(1979, 8, 16), Demo); // before the archive begins
    assert_eq!(selection.date(), date(2026, 8, 16));
}
