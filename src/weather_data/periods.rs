//! Assemble an observed period from the same station-matched feeds used by the day view.

use super::{DailySource, StationWeather};
use crate::archive::{DateSpan, PeriodAverage};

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
}
