//! History display data, separate from the observed readings used for archive statistics.

use super::super::{day_reading::Reading, observed::DaySources};
use crate::{
    archive::{CalendarDay, DailySource},
    catalog::Station,
    selection::{ArchiveDay, Selection},
    weather_data::{DailyReports, WeatherData, FORECAST_DAYS},
};
use chrono::{Datelike, NaiveDate};
use std::ops::RangeInclusive;

#[derive(Clone, Copy)]
pub(super) struct Entry {
    pub(super) date: NaiveDate,
    pub(super) reading: Reading,
}

pub(in crate::dashboard) struct HistoryEntries {
    date: NaiveDate,
    entries: Vec<Entry>,
}

impl HistoryEntries {
    pub(in crate::dashboard) fn new(
        selection: &Selection,
        archive: Option<&ArchiveDay<'_>>,
        station: Option<&Station>,
        reports: DailyReports<'_>,
        data: &WeatherData,
    ) -> Self {
        let date = selection.date();
        let day = CalendarDay::from(date);
        let today = selection.today();
        let entries = if let Some(station) = station {
            // Include the current year's counterpart even when an older year is selected.
            let through = today.checked_add_signed(FORECAST_DAYS).unwrap_or(today);
            day.dates_through(through)
                .filter_map(|date| {
                    DaySources::new(
                        date,
                        today,
                        reports,
                        data.point_forecast(station, date).value().copied(),
                        data.archived_forecast(station, date).value(),
                    )
                    .choose(DailySource::Automatic)
                    .map(|reading| Entry {
                        date,
                        reading: reading.temperatures(),
                    })
                })
                .collect()
        } else {
            archive
                .into_iter()
                .flat_map(|day| day.history.instances())
                .map(|instance| Entry {
                    date: instance.date,
                    reading: Reading::observed(instance.weather, DailySource::Automatic),
                })
                .collect()
        };
        Self { date, entries }
    }

    pub(in crate::dashboard) fn date(&self) -> NaiveDate {
        self.date
    }

    pub(in crate::dashboard) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Keep a row for the date we're browsing even if both observations and forecasts are absent.
    pub(super) fn years(&self) -> RangeInclusive<i32> {
        let year = self.date.year();
        let first = self
            .entries
            .last()
            .map_or(year, |entry| entry.date.year().min(year));
        let last = self
            .entries
            .first()
            .map_or(year, |entry| entry.date.year().max(year));
        first..=last
    }

    pub(super) fn in_year(&self, year: i32) -> Option<Entry> {
        self.entries
            .iter()
            .find(|entry| entry.date.year() == year)
            .copied()
    }
}
