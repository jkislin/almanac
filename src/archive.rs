//! Groups daily readings by calendar day and calculates historical records and averages.

mod calendar;
mod units;

#[cfg(test)]
mod tests;

pub(crate) use calendar::{max_days_in_month, CalendarDay, FIRST_DATE, FIRST_YEAR};
pub(crate) use units::Units;

use chrono::{Datelike, NaiveDate};
use std::{collections::BTreeMap, ops::RangeInclusive};

const BASELINE_YEARS: RangeInclusive<i32> = 1991..=2020;
const HISTORICAL_BASELINE_YEARS: RangeInclusive<i32> = 1971..=2000;

/// A reference period for same-calendar-day averages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BaselinePeriod {
    #[default]
    Modern,
    Historical,
}

impl BaselinePeriod {
    pub(crate) const ALL: [Self; 2] = [Self::Modern, Self::Historical];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Modern => "1991–2020",
            Self::Historical => "1971–2000",
        }
    }
}

/// One day's weather, in metric units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Weather {
    pub(crate) high_c: f64,
    pub(crate) low_c: f64,
    /// Missing precipitation is not a measurement of zero.
    pub(crate) precip_mm: Option<f64>,
}

/// Available daily readings for one station, indexed by their reported dates.
pub(crate) type DailyArchive = BTreeMap<NaiveDate, Weather>;

/// The weather on one date.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Instance {
    pub(crate) date: NaiveDate,
    pub(crate) weather: Weather,
}

impl Instance {
    pub(crate) fn year(self) -> i32 {
        self.date.year()
    }
}

/// Temperature extremes among a day's instances. A tie goes to the most recent year.
#[derive(Clone, Copy)]
pub(crate) struct Records {
    pub(crate) highest_high: Instance,
    pub(crate) lowest_high: Instance,
    pub(crate) highest_low: Instance,
    pub(crate) lowest_low: Instance,
}

impl Records {
    fn from_instances(newest: Instance, older: &[Instance]) -> Self {
        let mut records = Self {
            highest_high: newest,
            lowest_high: newest,
            highest_low: newest,
            lowest_low: newest,
        };
        // Walk newest to oldest. A tie must not replace the record.
        for &instance in older {
            let weather = instance.weather;
            if weather.high_c > records.highest_high.weather.high_c {
                records.highest_high = instance;
            }
            if weather.high_c < records.lowest_high.weather.high_c {
                records.lowest_high = instance;
            }
            if weather.low_c > records.highest_low.weather.low_c {
                records.highest_low = instance;
            }
            if weather.low_c < records.lowest_low.weather.low_c {
                records.lowest_low = instance;
            }
        }
        records
    }
}

/// Statistics for either the daily highs or the daily lows in the baseline.
#[derive(Clone, Copy)]
pub(crate) struct TemperatureBaseline {
    pub(crate) average_c: f64,
    /// Population standard deviation of the available temperatures, in °C.
    pub(crate) std_dev_c: f64,
}

/// Statistics over the available instances in one baseline period.
#[derive(Clone, Copy)]
pub(crate) struct Baseline {
    pub(crate) high: TemperatureBaseline,
    pub(crate) low: TemperatureBaseline,
    pub(crate) instance_count: usize,
}

impl Baseline {
    fn from_instances(instances: &[Instance], years: RangeInclusive<i32>) -> Option<Self> {
        let samples = instances
            .iter()
            .filter(|instance| years.contains(&instance.year()));
        let (mut high_total, mut low_total) = (0.0, 0.0);
        let mut instance_count = 0;
        for instance in samples.clone() {
            high_total += instance.weather.high_c;
            low_total += instance.weather.low_c;
            instance_count += 1;
        }
        if instance_count == 0 {
            return None;
        }
        let count = instance_count as f64;
        let average_high_c = high_total / count;
        let average_low_c = low_total / count;

        let mut high_squared_diffs = 0.0;
        let mut low_squared_diffs = 0.0;
        for instance in samples {
            high_squared_diffs += (instance.weather.high_c - average_high_c).powi(2);
            low_squared_diffs += (instance.weather.low_c - average_low_c).powi(2);
        }
        Some(Self {
            high: TemperatureBaseline {
                average_c: average_high_c,
                std_dev_c: (high_squared_diffs / count).sqrt(),
            },
            low: TemperatureBaseline {
                average_c: average_low_c,
                std_dev_c: (low_squared_diffs / count).sqrt(),
            },
            instance_count,
        })
    }
}

/// Statistics for the available observations on one city's calendar day.
pub(crate) struct DayHistory {
    pub(crate) instance_count: usize,
    pub(crate) records: Records,
    /// Absent if no instance falls in the baseline years.
    pub(crate) baseline: Option<Baseline>,
    pub(crate) historical_baseline: Option<Baseline>,
}

impl DayHistory {
    /// Build statistics from dated observations in newest-first order.
    pub(crate) fn from_instances(instances: &[Instance]) -> Option<Self> {
        let (&newest, older) = instances.split_first()?;
        let records = Records::from_instances(newest, older);
        let baseline = Baseline::from_instances(instances, BASELINE_YEARS);
        let historical_baseline = Baseline::from_instances(instances, HISTORICAL_BASELINE_YEARS);
        Some(Self {
            instance_count: instances.len(),
            records,
            baseline,
            historical_baseline,
        })
    }

    pub(crate) fn baseline_for(&self, period: BaselinePeriod) -> Option<Baseline> {
        match period {
            BaselinePeriod::Modern => self.baseline,
            BaselinePeriod::Historical => self.historical_baseline,
        }
    }
}
