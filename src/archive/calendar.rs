//! Recurring calendar days, weeks, months, and weather seasons for the archive.

use chrono::{Datelike, NaiveDate};

#[cfg(test)]
mod tests;

/// The regular archive begins in 1961. Earlier records are loaded only on request.
pub(crate) const FIRST_DATE: NaiveDate = january_first(1961);
pub(crate) const OLDER_FIRST_DATE: NaiveDate = january_first(1931);

const fn january_first(year: i32) -> NaiveDate {
    match NaiveDate::from_ymd_opt(year, 1, 1) {
        Some(date) => date,
        None => panic!("invalid first archive date"),
    }
}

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

    /// This day in every year within the archive bounds, newest first. Years without the day
    /// (February 29) and dates still in the future are skipped.
    pub(crate) fn dates_between(
        self,
        start: NaiveDate,
        through: NaiveDate,
    ) -> impl Iterator<Item = NaiveDate> {
        (start.year()..=through.year())
            .rev()
            .filter_map(move |year| {
                self.in_year(year)
                    .filter(|date| (start..=through).contains(date))
            })
    }

    /// The latest date on or before `preferred_year`, or the newest date if none is that old.
    pub(crate) fn resolve(
        self,
        preferred_year: i32,
        start: NaiveDate,
        through: NaiveDate,
    ) -> Option<NaiveDate> {
        self.dates_between(start, through)
            .find(|date| date.year() <= preferred_year)
            .or_else(|| self.dates_between(start, through).next())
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

/// Inclusive dates in a local calendar period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DateSpan {
    pub(crate) start: NaiveDate,
    pub(crate) end: NaiveDate,
}

impl DateSpan {
    pub(crate) fn year(self) -> i32 {
        // Winter is identified by its January/February year, not its December start.
        self.end.year()
    }

    pub(crate) fn contains(self, date: NaiveDate) -> bool {
        (self.start..=self.end).contains(&date)
    }

    pub(crate) fn len(self) -> usize {
        (self.end - self.start).num_days() as usize + 1
    }

    pub(crate) fn days(self) -> impl Iterator<Item = NaiveDate> {
        self.start.iter_days().take(self.len())
    }
}

/// Week 1 begins January 1. Week 52 absorbs the remaining one or two days.
/// This is a fixed day-of-year bucket, not an ISO week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CalendarWeek(u32);

impl CalendarWeek {
    pub(crate) const LAST: u32 = 52;

    #[cfg(test)]
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        (1..=Self::LAST).map(Self)
    }

    pub(crate) fn number(self) -> u32 {
        self.0
    }

    pub(crate) fn in_year(self, year: i32) -> Option<DateSpan> {
        let start = NaiveDate::from_yo_opt(year, (self.0 - 1) * 7 + 1)?;
        let end = if self.0 == Self::LAST {
            NaiveDate::from_ymd_opt(year, 12, 31)?
        } else {
            NaiveDate::from_yo_opt(year, self.0 * 7)?
        };
        Some(DateSpan { start, end })
    }
}

impl From<NaiveDate> for CalendarWeek {
    fn from(date: NaiveDate) -> Self {
        Self((date.ordinal0() / 7 + 1).min(Self::LAST))
    }
}

/// Northern Hemisphere meteorological seasons. Winter ends in its labeled year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Season {
    Winter,
    Spring,
    Summer,
    Fall,
}

impl Season {
    const ALL: [Self; 4] = [Self::Winter, Self::Spring, Self::Summer, Self::Fall];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Winter => "Winter",
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Fall => "Fall",
        }
    }

    fn in_year(self, year: i32) -> Option<DateSpan> {
        let (start_year, start_month, end_month) = match self {
            Self::Winter => (year.checked_sub(1)?, 12, 2),
            Self::Spring => (year, 3, 5),
            Self::Summer => (year, 6, 8),
            Self::Fall => (year, 9, 11),
        };
        Some(DateSpan {
            start: NaiveDate::from_ymd_opt(start_year, start_month, 1)?,
            end: month_span(year, end_month)?.end,
        })
    }
}

impl From<NaiveDate> for Season {
    fn from(date: NaiveDate) -> Self {
        match date.month() {
            3..=5 => Self::Spring,
            6..=8 => Self::Summer,
            9..=11 => Self::Fall,
            _ => Self::Winter,
        }
    }
}

fn month_span(year: i32, month: u32) -> Option<DateSpan> {
    let start = NaiveDate::from_ymd_opt(year, month, 1)?;
    let end = (28..=max_days_in_month(month))
        .rev()
        .find_map(|day| NaiveDate::from_ymd_opt(year, month, day))?;
    Some(DateSpan { start, end })
}

/// The available resolutions for a city's archive and chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Resolution {
    #[default]
    Day,
    Week,
    Month,
    Season,
}

impl Resolution {
    pub(crate) const ALL: [Self; 4] = [Self::Day, Self::Week, Self::Month, Self::Season];

    pub(crate) fn requires_coverage_to_date(self) -> bool {
        matches!(self, Self::Month | Self::Season)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Day => "Day",
            Self::Week => "Week",
            Self::Month => "Month",
            Self::Season => "Season",
        }
    }

    pub(crate) fn year_of(self, date: NaiveDate) -> i32 {
        let year = date.year();
        if self == Self::Season && date.month() == 12 {
            year + 1
        } else {
            year
        }
    }

    /// The corresponding period in another year, preserving its calendar identity.
    pub(crate) fn in_year(self, date: NaiveDate, year: i32) -> Option<DateSpan> {
        match self {
            Self::Day => {
                let day = CalendarDay::from(date).in_year(year)?;
                Some(DateSpan {
                    start: day,
                    end: day,
                })
            }
            Self::Week => CalendarWeek::from(date).in_year(year),
            Self::Month => month_span(year, date.month()),
            Self::Season => Season::from(date).in_year(year),
        }
    }

    pub(crate) fn span(self, date: NaiveDate) -> DateSpan {
        self.in_year(date, self.year_of(date))
            .expect("a valid archive date has a calendar period")
    }

    /// Aggregate periods offered by the picker. A day is selected with month and day controls.
    pub(crate) fn spans_in_year(self, year: i32) -> impl DoubleEndedIterator<Item = DateSpan> {
        let count = match self {
            Self::Day => 0,
            Self::Week => CalendarWeek::LAST,
            Self::Month => 12,
            Self::Season => 4,
        };
        (0..count).filter_map(move |i| match self {
            Self::Day => None,
            Self::Week => CalendarWeek(i + 1).in_year(year),
            Self::Month => month_span(year, i + 1),
            Self::Season => Season::ALL[i as usize].in_year(year),
        })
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
