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

/// Which weather data the app should show. Demo data are always a deliberate choice.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum DataMode {
    #[default]
    Real,
    Demo,
}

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

/// Statistics over the available instances in [`BASELINE_YEARS`].
#[derive(Clone, Copy)]
pub(crate) struct Baseline {
    pub(crate) high: TemperatureBaseline,
    pub(crate) low: TemperatureBaseline,
    average_precip_mm: f64,
    pub(crate) instance_count: usize,
}

impl Baseline {
    fn from_instances(instances: &[Instance]) -> Option<Self> {
        let samples = instances
            .iter()
            .filter(|instance| BASELINE_YEARS.contains(&instance.year()));
        let mut total = Weather::default();
        let mut instance_count = 0;
        for instance in samples.clone() {
            total.high_c += instance.weather.high_c;
            total.low_c += instance.weather.low_c;
            total.precip_mm += instance.weather.precip_mm;
            instance_count += 1;
        }
        if instance_count == 0 {
            return None;
        }
        let count = instance_count as f64;
        let average_high_c = total.high_c / count;
        let average_low_c = total.low_c / count;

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
            average_precip_mm: total.precip_mm / count,
            instance_count,
        })
    }

    fn average(self) -> Weather {
        Weather {
            high_c: self.high.average_c,
            low_c: self.low.average_c,
            precip_mm: self.average_precip_mm,
        }
    }
}

/// The nonempty archive for one city and calendar day. Missing years have no instance.
pub(crate) struct DayHistory {
    instances: Vec<Instance>,
    pub(crate) records: Records,
    /// Absent if no instance falls in the baseline years.
    pub(crate) baseline: Option<Baseline>,
}

impl DayHistory {
    /// All instances of `day` up to `today`; `None` if there are none.
    pub(crate) fn new(place: &Place, day: CalendarDay, today: NaiveDate) -> Option<Self> {
        let instances: Vec<Instance> = day
            .dates_through(today)
            .map(|date| Instance {
                date,
                weather: demo_weather::generate(place, date),
            })
            .collect();
        let (&newest, older) = instances.split_first()?;
        let records = Records::from_instances(newest, older);
        let baseline = Baseline::from_instances(&instances);
        Some(Self {
            instances,
            records,
            baseline,
        })
    }

    /// The available instances, newest first.
    pub(crate) fn instances(&self) -> &[Instance] {
        &self.instances
    }

    /// The oldest to newest year with data, including any gaps between them.
    pub(crate) fn years(&self) -> RangeInclusive<i32> {
        let oldest = self
            .instances
            .last()
            .expect("history has at least one instance");
        oldest.year()..=self.instances[0].year()
    }

    pub(crate) fn average(&self) -> Option<Weather> {
        self.baseline.map(Baseline::average)
    }

    pub(crate) fn in_year(&self, year: i32) -> Option<Instance> {
        self.instances
            .iter()
            .copied()
            .find(|instance| instance.year() == year)
    }

    /// The date of the nearest instance before `year`.
    pub(crate) fn instance_before(&self, year: i32) -> Option<NaiveDate> {
        self.instances
            .iter()
            .find(|instance| instance.year() < year)
            .map(|instance| instance.date)
    }

    /// The date of the nearest instance after `year`.
    pub(crate) fn instance_after(&self, year: i32) -> Option<NaiveDate> {
        self.instances
            .iter()
            .rev()
            .find(|instance| instance.year() > year)
            .map(|instance| instance.date)
    }
}
