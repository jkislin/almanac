//! Calendar days (a month and day with no year) and the dated editions the archive holds for one.

use chrono::{Datelike, NaiveDate};

/// The archive begins in this year.
pub const FIRST_YEAR: i32 = 1980;

/// Any leap year will do: it lets every calendar day, including February 29, be represented.
const LEAP_YEAR: i32 = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDay {
    month: u32,
    day: u32,
}

impl CalendarDay {
    pub fn new(month: u32, day: u32) -> Option<Self> {
        NaiveDate::from_ymd_opt(LEAP_YEAR, month, day).map(Self::from)
    }

    pub fn in_year(self, year: i32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(year, self.month, self.day)
    }

    /// For example "Aug 16".
    pub fn short_label(self) -> String {
        self.in_leap_year().format("%b %-d").to_string()
    }

    /// The day's position (1–366) in a leap year, so February 29 has a place of its own.
    pub fn day_of_year(self) -> u32 {
        self.in_leap_year().ordinal()
    }

    /// This day in every year from `FIRST_YEAR` to `today`'s, newest first. Years without the day
    /// (February 29) and dates still in the future are skipped.
    pub fn editions(self, today: NaiveDate) -> impl Iterator<Item = NaiveDate> {
        (FIRST_YEAR..=today.year())
            .rev()
            .filter_map(move |year| self.in_year(year).filter(|&date| date <= today))
    }

    /// The edition in `preferred_year`, or the nearest earlier one if that year has none (February
    /// 29, or a day still ahead in the current year).
    pub fn resolve(self, preferred_year: i32, today: NaiveDate) -> Option<NaiveDate> {
        self.editions(today)
            .find(|date| date.year() <= preferred_year)
            .or_else(|| self.editions(today).next())
    }

    fn in_leap_year(self) -> NaiveDate {
        NaiveDate::from_ymd_opt(LEAP_YEAR, self.month, self.day)
            .expect("every calendar day exists in a leap year")
    }
}

impl From<NaiveDate> for CalendarDay {
    fn from(date: NaiveDate) -> Self {
        Self {
            month: date.month(),
            day: date.day(),
        }
    }
}

/// The most days a month can have; February counts 29 so leap days can be chosen.
pub fn max_days_in_month(month: u32) -> u32 {
    match month {
        2 => 29,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
