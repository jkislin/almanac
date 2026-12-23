//! The city and date the user is looking at, whether or not weather data are available.

use crate::{
    archive::{CalendarDay, DateSpan, Resolution, FIRST_DATE},
    catalog::Place,
    weather_data::FORECAST_DAYS,
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(crate) struct Selection {
    place: &'static Place,
    /// Today's date in the city's time zone.
    today: NaiveDate,
    date: NaiveDate,
    first_date: NaiveDate,
    resolution: Resolution,
}

impl Selection {
    /// Opens `place` on its current day.
    pub(crate) fn open(place: &'static Place, now: DateTime<Utc>) -> Self {
        let today = place.local_day(now);
        Self {
            place,
            today,
            date: today,
            first_date: FIRST_DATE,
            resolution: Resolution::Day,
        }
    }

    pub(crate) fn place(&self) -> &'static Place {
        self.place
    }

    pub(crate) fn date(&self) -> NaiveDate {
        self.date
    }

    pub(crate) fn first_date(&self) -> NaiveDate {
        self.first_date
    }

    pub(crate) fn set_first_date(&mut self, first_date: NaiveDate) {
        self.first_date = first_date;
        self.date = self.date.max(first_date);
    }

    pub(crate) fn today(&self) -> NaiveDate {
        self.today
    }

    pub(crate) fn is_today(&self) -> bool {
        self.date() == self.today
    }

    pub(crate) fn resolution(&self) -> Resolution {
        self.resolution
    }

    pub(crate) fn set_resolution(&mut self, resolution: Resolution) {
        self.resolution = resolution;
        if resolution != Resolution::Day {
            // Aggregate views stop at the period containing today.
            self.date = self.date.min(self.today);
        }
    }

    pub(crate) fn period(&self) -> DateSpan {
        self.resolution.span(self.date)
    }

    pub(crate) fn last_selectable_date(&self) -> NaiveDate {
        self.last_allowed_date(self.today)
    }

    /// Follows the clock past local midnight. If "today" was selected it stays selected; a
    /// historical date stays on the same year.
    pub(crate) fn refresh_today(&mut self, now: DateTime<Utc>) {
        let today = self.place.local_day(now);
        if today == self.today {
            return;
        }
        if self.is_today() {
            self.date = today;
        } else if self.date > self.last_allowed_date(today) {
            self.date = match self.resolution {
                Resolution::Day => CalendarDay::from(self.date)
                    .resolve(self.date.year(), self.first_date, today)
                    .unwrap_or(today),
                _ => today,
            };
        }
        self.today = today;
    }

    /// Selects a date in the archive or forecast window.
    pub(crate) fn set_date(&mut self, date: NaiveDate) {
        if (self.first_date..=self.last_selectable_date()).contains(&date) {
            self.date = date;
        }
    }

    fn last_allowed_date(&self, today: NaiveDate) -> NaiveDate {
        match self.resolution {
            Resolution::Day => today.checked_add_signed(FORECAST_DAYS).unwrap_or(today),
            _ => today,
        }
    }
}
