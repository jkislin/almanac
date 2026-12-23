//! History display data, separate from the observed readings used for archive statistics.

use crate::{
    archive::{DateSpan, Instance, OLDER_FIRST_DATE, Resolution, TemperatureHistory},
    dashboard::date_bar::{date_span_label, period_label},
    selection::Selection,
    weather_data::{DailySource, ObservationSite, ObservedPeriod, Reading, StationWeather},
};
use chrono::Datelike;
use chrono::NaiveDate;
use std::ops::RangeInclusive;

#[derive(Clone, Copy)]
pub(super) struct Entry {
    span: DateSpan,
    pub(super) reading: Reading,
    period: Option<ObservedPeriod>,
}

impl Entry {
    pub(super) fn date(self) -> NaiveDate {
        self.span.start.max(OLDER_FIRST_DATE)
    }

    pub(super) fn year(self) -> i32 {
        self.span.year()
    }

    pub(super) fn marked(self) -> bool {
        self.reading.marked() || self.period.is_some_and(|period| period.sources.acis)
    }

    pub(super) fn includes_source(self, source: DailySource) -> bool {
        self.period.map_or(self.reading.source == source, |period| {
            period.sources.contains(source)
        })
    }

    pub(super) fn site(self) -> ObservationSite {
        self.period.map_or_else(
            || {
                if self.reading.source == DailySource::ThreadEx {
                    ObservationSite::Area
                } else {
                    ObservationSite::Station
                }
            },
            |period| period.sources.site(),
        )
    }
}

pub(in crate::dashboard) struct HistoryEntries {
    date: NaiveDate,
    entries: Vec<Entry>,
    distinguishes_area: bool,
    resolution: Resolution,
}

impl HistoryEntries {
    pub(in crate::dashboard) fn from_station(
        selection: &Selection,
        station: &StationWeather<'_>,
    ) -> (Self, Option<TemperatureHistory>) {
        let date = selection.date();
        let resolution = selection.resolution();
        let through = selection.last_selectable_date();
        let mut entries = Vec::new();
        let mut observations = Vec::new();
        for year in (selection.first_date().year()..=resolution.year_of(through)).rev() {
            let Some(span) = resolution.in_year(date, year) else {
                continue;
            };
            let (entry, observed) = match resolution {
                Resolution::Day => {
                    if span.start > through {
                        continue;
                    }
                    let Some(reading) = station.choose(span.start, DailySource::Automatic) else {
                        continue;
                    };
                    (
                        Entry {
                            span,
                            reading: reading.temperatures(),
                            period: None,
                        },
                        reading.observation(),
                    )
                }
                _ => {
                    if span.end >= through {
                        continue;
                    }
                    let period = station.observed_period(span);
                    let Some(weather) = period.average.weather(resolution) else {
                        continue;
                    };
                    (
                        Entry {
                            span,
                            reading: Reading::from_period(weather),
                            period: Some(period),
                        },
                        Some(weather),
                    )
                }
            };
            if let Some(weather) = observed {
                observations.push(Instance { year, weather });
            }
            entries.push(entry);
        }
        (
            Self {
                date,
                entries,
                distinguishes_area: station.station.threadex.is_some(),
                resolution,
            },
            TemperatureHistory::from_instances(&observations),
        )
    }

    pub(super) fn is_leap_day(&self) -> bool {
        self.resolution == Resolution::Day
            && crate::archive::CalendarDay::from(self.date).is_leap_day()
    }

    pub(super) fn selected_year(&self) -> i32 {
        self.resolution.year_of(self.date)
    }

    pub(in crate::dashboard) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(super) fn resolution(&self) -> Resolution {
        self.resolution
    }

    pub(in crate::dashboard) fn period_label(&self) -> String {
        period_label(self.resolution, self.date)
    }

    pub(super) fn reading_detail(&self, entry: Entry) -> String {
        if let Some(period) = entry.period {
            let source = if self.distinguishes_area {
                match entry.site() {
                    ObservationSite::Area => " · Saranac Lake Area",
                    ObservationSite::Mixed => " · Area + Airport",
                    ObservationSite::Station => " · Airport",
                }
            } else {
                ""
            };
            let preliminary = if period.sources.acis {
                " · Includes preliminary observations"
            } else {
                ""
            };
            return format!(
                "{} · {}/{} days observed{source}{preliminary}",
                date_span_label(entry.span),
                period.average.observed_days,
                period.average.total_days
            );
        }
        let reading = entry.reading;
        if self.distinguishes_area && reading.source != DailySource::ThreadEx {
            format!("Airport · {}", reading.day_type())
        } else {
            reading.day_type().to_owned()
        }
    }

    /// Keep the selected year on the axis even if its reading is missing.
    pub(super) fn years(&self) -> RangeInclusive<i32> {
        let year = self.selected_year();
        let first = self
            .entries
            .last()
            .map_or(year, |entry| entry.year().min(year));
        let last = self
            .entries
            .first()
            .map_or(year, |entry| entry.year().max(year));
        first..=last
    }

    pub(super) fn in_year(&self, year: i32) -> Option<Entry> {
        // Reverse the comparison because entries are stored newest first.
        let index = self
            .entries
            .binary_search_by(|entry| year.cmp(&entry.year()))
            .ok()?;
        Some(self.entries[index])
    }
}
