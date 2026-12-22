//! Builds a city's history for one calendar day, such as August 16, across the simulated archive.

mod calendar;
mod demo_weather;
mod units;

#[cfg(test)]
mod tests;

pub(crate) use calendar::{max_days_in_month, CalendarDay, FIRST_YEAR};
pub(crate) use units::Units;

use crate::catalog::Place;
use chrono::{Datelike, NaiveDate};
use std::ops::RangeInclusive;

/// The years averaged to say what a day is usually like.
pub(crate) const BASELINE_YEARS: RangeInclusive<i32> = 1991..=2020;

/// One day's weather, in metric units.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Weather {
    pub(crate) high_c: f64,
    pub(crate) low_c: f64,
    pub(crate) precip_mm: f64,
}

/// The weather on one date.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Edition {
    pub(crate) date: NaiveDate,
    pub(crate) weather: Weather,
}

impl Edition {
    pub(crate) fn year(self) -> i32 {
        self.date.year()
    }
}

/// The extremes among a day's editions. When years tie, the most recent one holds the record.
#[derive(Clone, Copy)]
pub(crate) struct Records {
    pub(crate) highest_high: Edition,
    pub(crate) lowest_high: Edition,
    pub(crate) highest_low: Edition,
    pub(crate) lowest_low: Edition,
    pub(crate) wettest: Edition,
}

impl Records {
    fn from_editions(newest: Edition, older: &[Edition]) -> Self {
        let mut records = Self {
            highest_high: newest,
            lowest_high: newest,
            highest_low: newest,
            lowest_low: newest,
            wettest: newest,
        };
        // Walk newest to oldest. A tie must not replace the record.
        for &edition in older {
            let weather = edition.weather;
            if weather.high_c > records.highest_high.weather.high_c {
                records.highest_high = edition;
            }
            if weather.high_c < records.lowest_high.weather.high_c {
                records.lowest_high = edition;
            }
            if weather.low_c > records.highest_low.weather.low_c {
                records.highest_low = edition;
            }
            if weather.low_c < records.lowest_low.weather.low_c {
                records.lowest_low = edition;
            }
            if weather.precip_mm > records.wettest.weather.precip_mm {
                records.wettest = edition;
            }
        }
        records
    }
}

/// Mean weather over the available editions in [`BASELINE_YEARS`].
#[derive(Clone, Copy)]
pub(crate) struct Baseline {
    pub(crate) average: Weather,
    pub(crate) edition_count: usize,
}

impl Baseline {
    fn from_editions(editions: &[Edition]) -> Option<Self> {
        let mut total = Weather::default();
        let mut edition_count = 0;
        for edition in editions {
            if BASELINE_YEARS.contains(&edition.year()) {
                total.high_c += edition.weather.high_c;
                total.low_c += edition.weather.low_c;
                total.precip_mm += edition.weather.precip_mm;
                edition_count += 1;
            }
        }
        if edition_count == 0 {
            return None;
        }
        let count = edition_count as f64;
        Some(Self {
            average: Weather {
                high_c: total.high_c / count,
                low_c: total.low_c / count,
                precip_mm: total.precip_mm / count,
            },
            edition_count,
        })
    }
}

/// The nonempty archive for one city and calendar day. Missing years have no edition.
pub(crate) struct DayHistory {
    editions: Vec<Edition>,
    pub(crate) records: Records,
    /// Absent if no edition falls in the baseline years.
    pub(crate) baseline: Option<Baseline>,
}

impl DayHistory {
    /// All editions of `day` up to `today`; `None` if there are none.
    pub(crate) fn new(place: &Place, day: CalendarDay, today: NaiveDate) -> Option<Self> {
        let editions: Vec<Edition> = day
            .editions(today)
            .map(|date| Edition {
                date,
                weather: demo_weather::generate(place, date),
            })
            .collect();
        let (&newest, older) = editions.split_first()?;
        let records = Records::from_editions(newest, older);
        let baseline = Baseline::from_editions(&editions);
        Some(Self {
            editions,
            records,
            baseline,
        })
    }

    /// The available editions, newest first.
    pub(crate) fn editions(&self) -> &[Edition] {
        &self.editions
    }

    /// The oldest to newest year with data, including any gaps between them.
    pub(crate) fn years(&self) -> RangeInclusive<i32> {
        let oldest = self
            .editions
            .last()
            .expect("history has at least one edition");
        oldest.year()..=self.editions[0].year()
    }

    pub(crate) fn average(&self) -> Option<Weather> {
        self.baseline.map(|baseline| baseline.average)
    }

    pub(crate) fn in_year(&self, year: i32) -> Option<Edition> {
        self.editions
            .iter()
            .copied()
            .find(|edition| edition.year() == year)
    }

    /// The date of the nearest edition before `year`.
    pub(crate) fn edition_before(&self, year: i32) -> Option<NaiveDate> {
        self.editions
            .iter()
            .find(|edition| edition.year() < year)
            .map(|edition| edition.date)
    }

    /// The date of the nearest edition after `year`.
    pub(crate) fn edition_after(&self, year: i32) -> Option<NaiveDate> {
        self.editions
            .iter()
            .rev()
            .find(|edition| edition.year() > year)
            .map(|edition| edition.date)
    }
}
