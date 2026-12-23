//! The city and date the user is looking at, whether or not weather data are available.

use crate::{
    archive::{CalendarDay, FIRST_DATE},
    catalog::Place,
    weather_data::FORECAST_DAYS,
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};

#[cfg(test)]
mod tests;

pub(crate) struct Selection {
    place: &'static Place,
    /// Today's date in the city's time zone.
    today: NaiveDate,
    date: NaiveDate,
}

impl Selection {
    /// Opens `place` on its current day.
    pub(crate) fn open(place: &'static Place, now: DateTime<Utc>) -> Self {
        let today = place.local_day(now);
        Self {
            place,
            today,
            date: today,
        }
    }

    pub(crate) fn place(&self) -> &'static Place {
        self.place
    }

    pub(crate) fn date(&self) -> NaiveDate {
        self.date
    }

    pub(crate) fn today(&self) -> NaiveDate {
        self.today
    }

    pub(crate) fn is_today(&self) -> bool {
        self.date() == self.today
    }

    pub(crate) fn last_selectable_date(&self) -> NaiveDate {
        Self::last_allowed_date(self.today)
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
        } else if self.date > Self::last_allowed_date(today) {
            self.date = CalendarDay::from(self.date)
                .resolve(self.date.year(), today)
                .unwrap_or(today);
        }
        self.today = today;
    }

    /// Selects a date in the archive or forecast window.
    pub(crate) fn set_date(&mut self, date: NaiveDate) {
        if (FIRST_DATE..=self.last_selectable_date()).contains(&date) {
            self.date = date;
        }
    }

    fn last_allowed_date(today: NaiveDate) -> NaiveDate {
        today.checked_add_signed(FORECAST_DAYS).unwrap_or(today)
    }
}
