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
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 5, 0, 0).unwrap();
    let mut seattle = Selection::open(place("Seattle"), now);
    assert_eq!(seattle.date(), date(2026, 8, 16));
    assert_eq!(
        Selection::open(place("New York"), now).date(),
        date(2026, 8, 17)
    );

    seattle.set_date(date(2016, 8, 16));
    seattle.refresh_today(now + Duration::days(1));
    assert_eq!(seattle.date(), date(2016, 8, 16));
    assert_eq!(seattle.today(), date(2026, 8, 17));
}

#[test]
fn today_follows_local_midnight() {
    let now = Utc.with_ymd_and_hms(2027, 1, 1, 4, 59, 0).unwrap();
    let mut selection = Selection::open(place("New York"), now);
    assert_eq!(selection.date(), date(2026, 12, 31));
    selection.refresh_today(now + Duration::minutes(2));
    assert_eq!(selection.date(), date(2027, 1, 1));
    assert!(selection.is_today());
}

#[test]
fn only_dates_from_the_archive_start_through_the_forecast_window_can_open() {
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    let mut selection = Selection::open(place("Seattle"), now);
    selection.set_date(date(1965, 1, 1));
    assert_eq!(selection.date(), FIRST_DATE);
    selection.set_date(date(1964, 12, 31));
    assert_eq!(selection.date(), FIRST_DATE);

    assert_eq!(selection.last_selectable_date(), date(2026, 8, 23));
    selection.set_date(date(2026, 8, 23));
    assert_eq!(selection.date(), date(2026, 8, 23));
    selection.set_date(date(2026, 8, 24));
    assert_eq!(selection.date(), date(2026, 8, 23));
}
