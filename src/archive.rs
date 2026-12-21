//! The weather archive: for one place and calendar day, an edition (that day's weather) for every
//! year, plus the records and average worked out from them.

mod calendar;
mod demo_weather;
mod units;

#[cfg(test)]
mod tests;

pub use calendar::{max_days_in_month, CalendarDay, FIRST_YEAR};
pub use units::Units;

use crate::catalog::Place;
use chrono::{Datelike, NaiveDate};
use std::ops::RangeInclusive;

/// The years averaged to say what a day is usually like.
pub const BASELINE_YEARS: RangeInclusive<i32> = 1991..=2020;

/// One day's weather, in metric units.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Weather {
    pub high_c: f64,
    pub low_c: f64,
    pub precip_mm: f64,
}

/// The weather on one date.
#[derive(Clone, Copy, Debug)]
pub struct Edition {
    pub date: NaiveDate,
    pub weather: Weather,
}

/// The extremes among a day's editions. When years tie, the most recent one holds the record.
#[derive(Clone, Copy)]
pub struct Records {
    pub highest_high: Edition,
    pub lowest_high: Edition,
    pub highest_low: Edition,
    pub lowest_low: Edition,
    pub wettest: Edition,
}

impl Records {
    fn of(editions: &[Edition]) -> Option<Self> {
        // Editions run newest to oldest, and only a strictly more extreme value replaces the
        // current record, so ties stay with the newer year.
        let (&newest, older) = editions.split_first()?;
        let extreme = |is_more_extreme: fn(&Weather, &Weather) -> bool| {
            older.iter().fold(newest, |record, &edition| {
                if is_more_extreme(&edition.weather, &record.weather) {
                    edition
                } else {
                    record
                }
            })
        };
        Some(Self {
            highest_high: extreme(|a, b| a.high_c > b.high_c),
            lowest_high: extreme(|a, b| a.high_c < b.high_c),
            highest_low: extreme(|a, b| a.low_c > b.low_c),
            lowest_low: extreme(|a, b| a.low_c < b.low_c),
            wettest: extreme(|a, b| a.precip_mm > b.precip_mm),
        })
    }
}

/// Every edition of one calendar day at one place, with what can be learned from them.
pub struct DayHistory {
    /// Newest first.
    pub editions: Vec<Edition>,
    /// The oldest and newest years that have an edition.
    pub years: RangeInclusive<i32>,
    pub records: Records,
    /// The mean weather over `BASELINE_YEARS`, or `None` if no edition falls in those years.
    pub average: Option<Weather>,
}

impl DayHistory {
    /// All editions of `day` up to `today`; `None` if there are none.
    pub fn new(place: &Place, day: CalendarDay, today: NaiveDate) -> Option<Self> {
        let editions: Vec<Edition> = day
            .editions(today)
            .map(|date| Edition {
                date,
                weather: demo_weather::generate(place, date),
            })
            .collect();
        let records = Records::of(&editions)?;
        let years = editions.last()?.date.year()..=editions.first()?.date.year();
        let average = mean(baseline_editions(&editions).map(|edition| edition.weather));
        Some(Self {
            editions,
            years,
            records,
            average,
        })
    }

    pub fn in_year(&self, year: i32) -> Option<Edition> {
        self.editions
            .iter()
            .find(|edition| edition.date.year() == year)
            .copied()
    }

    /// The date of the nearest edition before `year`.
    pub fn edition_before(&self, year: i32) -> Option<NaiveDate> {
        self.editions
            .iter()
            .find(|edition| edition.date.year() < year)
            .map(|edition| edition.date)
    }

    /// The date of the nearest edition after `year`.
    pub fn edition_after(&self, year: i32) -> Option<NaiveDate> {
        self.editions
            .iter()
            .rev()
            .find(|edition| edition.date.year() > year)
            .map(|edition| edition.date)
    }

    /// How many editions went into `average`.
    pub fn baseline_edition_count(&self) -> usize {
        baseline_editions(&self.editions).count()
    }
}

fn baseline_editions(editions: &[Edition]) -> impl Iterator<Item = &Edition> {
    editions
        .iter()
        .filter(|edition| BASELINE_YEARS.contains(&edition.date.year()))
}

fn mean(samples: impl Iterator<Item = Weather>) -> Option<Weather> {
    let mut total = Weather::default();
    let mut count = 0_u32;
    for sample in samples {
        total.high_c += sample.high_c;
        total.low_c += sample.low_c;
        total.precip_mm += sample.precip_mm;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let count = f64::from(count);
    Some(Weather {
        high_c: total.high_c / count,
        low_c: total.low_c / count,
        precip_mm: total.precip_mm / count,
    })
}
