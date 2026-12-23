//! Groups daily readings by calendar day and calculates historical records and averages.

mod calendar;
mod period;
mod units;

#[cfg(test)]
mod tests;

pub(crate) use calendar::{
    max_days_in_month, CalendarDay, CalendarWeek, DateSpan, Resolution, Season, FIRST_DATE,
    OLDER_FIRST_DATE,
};
pub(crate) use period::PeriodAverage;
pub(crate) use units::Units;

use chrono::NaiveDate;
use std::{collections::BTreeMap, ops::RangeInclusive};

/// A reference window for the same calendar period across years.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BaselinePeriod {
    #[default]
    Modern,
    Historical,
    WmoReference,
    Early,
    LongTerm,
}

impl BaselinePeriod {
    pub(crate) const ALL: [Self; 5] = [
        Self::Modern,
        Self::Historical,
        Self::WmoReference,
        Self::Early,
        Self::LongTerm,
    ];

    pub(crate) fn index(self) -> usize {
        self as usize
    }

    fn years(self) -> RangeInclusive<i32> {
        match self {
            Self::Modern => 1991..=2020,
            Self::Historical => 1971..=2000,
            Self::WmoReference => 1961..=1990,
            Self::Early => 1931..=1960,
            Self::LongTerm => 1971..=i32::MAX,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Modern => "1991–2020",
            Self::Historical => "1971–2000",
            Self::WmoReference => "1961–1990",
            Self::Early => "1931–1960",
            Self::LongTerm => "1971–present",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Modern => "Current NOAA/WMO reference window.",
            Self::Historical => "Earlier NOAA climate-normal window.",
            Self::WmoReference => "WMO reference window for long-term climate comparisons.",
            Self::Early => {
                "Former WMO standard window. Use Load older records to fetch it for this city."
            }
            Self::LongTerm => {
                "Custom average from 1971 through the latest qualifying observations."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TemperatureKind {
    High,
    Midpoint,
    Low,
}

impl TemperatureKind {
    pub(crate) const ALL: [Self; 3] = [Self::High, Self::Midpoint, Self::Low];
    pub(crate) const MIDPOINT_HINT: &str =
        "Halfway between the displayed high and low, not the median of hourly readings.";

    pub(crate) fn index(self) -> usize {
        self as usize
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Low => "Low",
            Self::Midpoint => "Midpoint",
        }
    }

    pub(crate) fn midpoint(high: f64, low: f64) -> f64 {
        (high + low) * 0.5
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

impl Weather {
    pub(crate) fn temperature(self, kind: TemperatureKind) -> f64 {
        match kind {
            TemperatureKind::High => self.high_c,
            TemperatureKind::Low => self.low_c,
            TemperatureKind::Midpoint => TemperatureKind::midpoint(self.high_c, self.low_c),
        }
    }
}

/// Available daily readings for one station, indexed by their reported dates.
pub(crate) type DailyArchive = BTreeMap<NaiveDate, Weather>;

/// An observed day or aggregate, indexed by the year in which its period ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Instance {
    pub(crate) year: i32,
    pub(crate) weather: Weather,
}

/// Temperature extremes among the period's instances. A tie goes to the most recent year.
#[derive(Clone, Copy)]
pub(crate) struct Records {
    ranges: [(Instance, Instance); TemperatureKind::ALL.len()],
}

impl Records {
    fn from_instances(newest: Instance, older: &[Instance]) -> Self {
        let mut ranges = [(newest, newest); TemperatureKind::ALL.len()];
        // Walk newest to oldest. A tie must not replace the record.
        for &instance in older {
            for (kind, (coldest, warmest)) in TemperatureKind::ALL.into_iter().zip(&mut ranges) {
                let temperature = instance.weather.temperature(kind);
                if temperature < coldest.weather.temperature(kind) {
                    *coldest = instance;
                }
                if temperature > warmest.weather.temperature(kind) {
                    *warmest = instance;
                }
            }
        }
        Self { ranges }
    }

    pub(crate) fn range(&self, kind: TemperatureKind) -> (Instance, Instance) {
        self.ranges[kind.index()]
    }
}

/// Statistics for one temperature series in the baseline.
#[derive(Clone, Copy)]
pub(crate) struct TemperatureBaseline {
    pub(crate) average_c: f64,
    /// Population standard deviation of the available temperatures, in °C.
    pub(crate) std_dev_c: f64,
}

/// Statistics over the available instances in one baseline period.
#[derive(Clone, Copy)]
pub(crate) struct Baseline {
    temperatures: [TemperatureBaseline; TemperatureKind::ALL.len()],
    pub(crate) instance_count: usize,
}

impl Baseline {
    fn from_instances(instances: &[Instance], years: RangeInclusive<i32>) -> Option<Self> {
        let samples = instances
            .iter()
            .filter(|instance| years.contains(&instance.year));
        let mut totals = [0.0; TemperatureKind::ALL.len()];
        let mut instance_count = 0;
        for instance in samples.clone() {
            for (kind, total) in TemperatureKind::ALL.into_iter().zip(&mut totals) {
                *total += instance.weather.temperature(kind);
            }
            instance_count += 1;
        }
        if instance_count == 0 {
            return None;
        }
        let count = instance_count as f64;
        let means = totals.map(|total| total / count);

        let mut squared_diffs = [0.0; TemperatureKind::ALL.len()];
        for instance in samples {
            for kind in TemperatureKind::ALL {
                let i = kind.index();
                squared_diffs[i] += (instance.weather.temperature(kind) - means[i]).powi(2);
            }
        }
        Some(Self {
            temperatures: std::array::from_fn(|i| TemperatureBaseline {
                average_c: means[i],
                std_dev_c: (squared_diffs[i] / count).sqrt(),
            }),
            instance_count,
        })
    }

    pub(crate) fn temperature(&self, kind: TemperatureKind) -> TemperatureBaseline {
        self.temperatures[kind.index()]
    }
}

/// Statistics for one recurring calendar period, with one observed instance per year.
pub(crate) struct TemperatureHistory {
    pub(crate) instance_count: usize,
    pub(crate) records: Records,
    /// A window without any available instances has no average.
    baselines: [Option<Baseline>; BaselinePeriod::ALL.len()],
}

impl TemperatureHistory {
    /// Build statistics from observations in newest-first year order.
    pub(crate) fn from_instances(instances: &[Instance]) -> Option<Self> {
        let (&newest, older) = instances.split_first()?;
        let records = Records::from_instances(newest, older);
        Some(Self {
            instance_count: instances.len(),
            records,
            baselines: BaselinePeriod::ALL
                .map(|period| Baseline::from_instances(instances, period.years())),
        })
    }

    pub(crate) fn baseline_for(&self, period: BaselinePeriod) -> Option<Baseline> {
        self.baselines[period.index()]
    }
}
