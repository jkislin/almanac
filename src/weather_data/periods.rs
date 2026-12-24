//! Assemble an observed period from the same station-matched feeds used by the day view.

use super::{DailySource, StationWeather};
use crate::archive::{DateSpan, PeriodAverage, Resolution};
use chrono::NaiveDate;
use std::{collections::BTreeMap, ops::RangeInclusive};

#[cfg(test)]
mod tests;

/// Which daily sources contributed to an aggregate. One date is counted only once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ObservationSources {
    pub(crate) noaa: bool,
    pub(crate) acis: bool,
    pub(crate) area: bool,
}

impl ObservationSources {
    fn insert(&mut self, source: DailySource) {
        match source {
            DailySource::Noaa => self.noaa = true,
            DailySource::Acis => self.acis = true,
            DailySource::ThreadEx => self.area = true,
            _ => unreachable!("an observed day has an observation source"),
        }
    }

    pub(crate) fn contains(self, source: DailySource) -> bool {
        match source {
            DailySource::Noaa => self.noaa,
            DailySource::Acis => self.acis,
            DailySource::ThreadEx => self.area,
            _ => false,
        }
    }

    pub(crate) fn site(self) -> ObservationSite {
        match (self.area, self.noaa || self.acis) {
            (true, true) => ObservationSite::Mixed,
            (true, false) => ObservationSite::Area,
            _ => ObservationSite::Station,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObservationSite {
    Area,
    Mixed,
    Station,
}

#[derive(Clone, Copy)]
pub(crate) struct ObservedPeriod {
    pub(crate) average: PeriodAverage,
    pub(crate) sources: ObservationSources,
}

impl StationWeather<'_> {
    pub(crate) fn observed_period(&self, span: DateSpan) -> ObservedPeriod {
        let mut sources = ObservationSources::default();
        let average = PeriodAverage::from_days(span, self.today, |date| {
            let (weather, source) = self.observation(date)?;
            sources.insert(source);
            Some(weather)
        });
        ObservedPeriod { average, sources }
    }

    pub(crate) fn covered_periods(&self, resolution: Resolution) -> CoveredPeriods<'_> {
        debug_assert!(resolution.requires_coverage_to_date());
        let bounds = [
            self.archive().value().and_then(date_bounds),
            self.recent().value().and_then(date_bounds),
            self.area().value().and_then(date_bounds),
            self.older_station().and_then(date_bounds),
            self.older_area().and_then(date_bounds),
        ]
        .into_iter()
        .flatten()
        .reduce(|a, b| DateSpan {
            start: a.start.min(b.start),
            end: a.end.max(b.end),
        })
        .and_then(|span| {
            let start = span.start.max(self.first_date());
            let end = span.end.min(self.today.pred_opt()?);
            (start <= end).then_some(DateSpan { start, end })
        });
        CoveredPeriods {
            station: self,
            resolution,
            bounds,
        }
    }
}

fn date_bounds<T>(archive: &BTreeMap<NaiveDate, T>) -> Option<DateSpan> {
    Some(DateSpan {
        start: *archive.first_key_value()?.0,
        end: *archive.last_key_value()?.0,
    })
}

/// Browse months and seasons with enough observations for an average.
pub(crate) struct CoveredPeriods<'a> {
    station: &'a StationWeather<'a>,
    resolution: Resolution,
    bounds: Option<DateSpan>,
}

impl CoveredPeriods<'_> {
    pub(crate) fn includes(&self, span: DateSpan) -> bool {
        let Some(bounds) = self.bounds else {
            return false;
        };
        // Skip periods that cannot qualify even if every day inside the observed bounds is present.
        let overlap = (span.end.min(bounds.end) - span.start.max(bounds.start)).num_days() + 1;
        overlap >= PeriodAverage::required_days(span.len()) as i64
            && self
                .station
                .observed_period(span)
                .average
                .weather(self.resolution)
                .is_some()
    }

    pub(crate) fn in_year(&self, year: i32) -> impl DoubleEndedIterator<Item = DateSpan> + '_ {
        self.resolution
            .spans_in_year(year)
            .filter(|&span| self.includes(span))
    }

    pub(crate) fn years(&self) -> RangeInclusive<i32> {
        let (first, last) = self.bounds.map_or((1, 0), |span| {
            (
                self.resolution.year_of(span.start),
                self.resolution.year_of(span.end),
            )
        });
        first..=last
    }

    /// Prefer the same month or season; otherwise open the latest qualifying one in that year.
    pub(crate) fn pick_year(&self, date: NaiveDate, year: i32) -> Option<DateSpan> {
        self.resolution
            .in_year(date, year)
            .filter(|&span| self.includes(span))
            .or_else(|| self.in_year(year).next_back())
    }

    /// Preserve a qualifying selection. Otherwise prefer the closest period on or before it.
    pub(crate) fn resolve(&self, date: NaiveDate) -> Option<NaiveDate> {
        if self.includes(self.resolution.span(date)) {
            return Some(date);
        }
        let year = self.resolution.year_of(date);
        self.years()
            .rev()
            .skip_while(|&candidate| candidate > year)
            .flat_map(|candidate| self.in_year(candidate).rev())
            .find(|span| span.start <= date)
            .or_else(|| {
                self.years()
                    .skip_while(|&candidate| candidate < year)
                    .flat_map(|candidate| self.in_year(candidate))
                    .find(|span| span.start > date)
            })
            .map(|span| span.start.max(self.station.first_date()))
    }
}
