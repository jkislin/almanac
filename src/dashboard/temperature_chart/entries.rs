//! History display data, separate from the observed readings used for archive statistics.

use crate::{
    archive::{CalendarDay, DataMode, DayHistory, Instance},
    selection::Selection,
    weather_data::{DailySource, Reading, StationWeather},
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
    distinguishes_area: bool,
}

impl HistoryEntries {
    pub(in crate::dashboard) fn real(
        selection: &Selection,
        station: &StationWeather<'_>,
    ) -> (Self, Option<DayHistory>) {
        let date = selection.date();
        let day = CalendarDay::from(date);
        // Resolve source priority once per year, keeping forecasts out of archive statistics.
        let through = selection.last_selectable_date(DataMode::Real);
        let mut entries = Vec::new();
        let mut observations = Vec::new();
        for date in day.dates_through(through) {
            let Some(reading) = station.choose(date, DailySource::Automatic) else {
                continue;
            };
            if let Some(weather) = reading.observation() {
                observations.push(Instance { date, weather });
            }
            entries.push(Entry {
                date,
                reading: reading.temperatures(),
            });
        }
        (
            Self {
                date,
                entries,
                distinguishes_area: station.station.threadex.is_some(),
            },
            DayHistory::from_instances(observations),
        )
    }

    pub(in crate::dashboard) fn demo(date: NaiveDate, history: Option<&DayHistory>) -> Self {
        let entries = history
            .into_iter()
            .flat_map(DayHistory::instances)
            .map(|instance| Entry {
                date: instance.date,
                reading: Reading::observed(instance.weather, DailySource::Automatic),
            })
            .collect();
        Self {
            date,
            entries,
            distinguishes_area: false,
        }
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

    pub(super) fn reading_detail(&self, reading: Reading) -> String {
        if self.distinguishes_area && reading.source != DailySource::ThreadEx {
            format!("Airport · {}", reading.day_type())
        } else {
            reading.day_type().to_owned()
        }
    }

    /// Keep the selected year on the axis even if its reading is missing.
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
        // Reverse the comparison because entries are stored newest first.
        let index = self
            .entries
            .binary_search_by(|entry| year.cmp(&entry.date.year()))
            .ok()?;
        Some(self.entries[index])
    }
}
