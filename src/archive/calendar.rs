//! Calendar days (month and day without a year) and their valid dates in the archive.

use chrono::{Datelike, NaiveDate};

/// The archive begins in this year.
pub(crate) const FIRST_YEAR: i32 = 1965;
pub(crate) const FIRST_DATE: NaiveDate = match NaiveDate::from_ymd_opt(FIRST_YEAR, 1, 1) {
    Some(date) => date,
    None => panic!("invalid first archive date"),
};

const REFERENCE_LEAP_YEAR: i32 = 2000;

/// A month and day, stored in a fixed leap year so February 29 is representable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CalendarDay(NaiveDate);

impl CalendarDay {
    pub(crate) fn new(month: u32, day: u32) -> Option<Self> {
        NaiveDate::from_ymd_opt(REFERENCE_LEAP_YEAR, month, day).map(Self)
    }

    pub(crate) fn in_year(self, year: i32) -> Option<NaiveDate> {
        self.0.with_year(year)
    }

    pub(crate) fn is_leap_day(self) -> bool {
        self.0.month() == 2 && self.0.day() == 29
    }

    /// The day's position (1–366) in a leap year, so February 29 has a place of its own.
    pub(crate) fn day_of_year(self) -> u32 {
        self.0.ordinal()
    }

    /// This day in every year from `FIRST_YEAR` to `today`'s, newest first. Years without the day
    /// (February 29) and dates still in the future are skipped.
    pub(crate) fn dates_through(self, today: NaiveDate) -> impl Iterator<Item = NaiveDate> {
        (FIRST_YEAR..=today.year())
            .rev()
            .filter_map(move |year| self.in_year(year).filter(|&date| date <= today))
    }

    /// The latest date on or before `preferred_year`, or the newest date if none is that old.
    pub(crate) fn resolve(self, preferred_year: i32, today: NaiveDate) -> Option<NaiveDate> {
        self.dates_through(today)
            .find(|date| date.year() <= preferred_year)
            .or_else(|| self.dates_through(today).next())
    }
}

impl From<NaiveDate> for CalendarDay {
    fn from(date: NaiveDate) -> Self {
        Self(
            date.with_year(REFERENCE_LEAP_YEAR)
                .expect("valid month and day"),
        )
    }
}

/// The most days a month can have; February counts 29 so leap days can be chosen.
pub(crate) fn max_days_in_month(month: u32) -> u32 {
    match month {
        2 => 29,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
