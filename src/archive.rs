//! Groups daily readings by calendar day and calculates historical records and averages.

mod calendar;
mod demo_weather;
mod units;

#[cfg(test)]
mod tests;

pub(crate) use calendar::{max_days_in_month, CalendarDay, FIRST_YEAR};
pub(crate) use units::Units;

use crate::catalog::Place;
use chrono::{Datelike, NaiveDate};
use std::{collections::BTreeMap, ops::RangeInclusive};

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
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Weather {
    pub(crate) high_c: f64,
    pub(crate) low_c: f64,
    /// Missing precipitation is not a measurement of zero.
    pub(crate) precip_mm: Option<f64>,
}

/// Available daily readings for one station, indexed by their reported dates.
pub(crate) type DailyArchive = BTreeMap<NaiveDate, Weather>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DailySource {
    #[default]
    Automatic,
    Noaa,
    Acis,
    Forecast,
    ArchivedForecast,
}

impl DailySource {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Noaa => "NOAA/NCEI archive",
            Self::Acis => "RCC ACIS (preliminary)",
            Self::Forecast => "NWS forecast",
            Self::ArchivedForecast => "Archived forecast* (GFS MOS)",
        }
    }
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
    pub(crate) instance_count: usize,
}

impl Baseline {
    fn from_instances(instances: &[Instance]) -> Option<Self> {
        let samples = instances
            .iter()
            .filter(|instance| BASELINE_YEARS.contains(&instance.year()));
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

/// The nonempty archive for one city and calendar day. Missing years have no instance.
pub(crate) struct DayHistory {
    instances: Vec<Instance>,
    pub(crate) records: Records,
    /// Absent if no instance falls in the baseline years.
    pub(crate) baseline: Option<Baseline>,
}

impl DayHistory {
    /// The simulated instances of `day` up to `today`.
    pub(crate) fn new(place: &Place, day: CalendarDay, today: NaiveDate) -> Option<Self> {
        Self::from_readings(day, today, |date| Some(demo_weather::generate(place, date)))
    }

    /// Build the same-calendar-day history without substituting values for missing years.
    pub(crate) fn from_readings(
        day: CalendarDay,
        through: NaiveDate,
        reading: impl Fn(NaiveDate) -> Option<Weather>,
    ) -> Option<Self> {
        let instances: Vec<_> = day
            .dates_through(through)
            .filter_map(|date| reading(date).map(|weather| Instance { date, weather }))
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
