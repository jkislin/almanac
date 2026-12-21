//! What the user is looking at: a city, today's date there, and one edition of its day history.

use crate::{
    archive::{CalendarDay, DayHistory, Edition, FIRST_YEAR},
    catalog::Place,
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};

#[cfg(test)]
mod tests;

pub struct Selection {
    pub place: &'static Place,
    /// Today's date in the city's time zone.
    pub today: NaiveDate,
    /// Every edition of the selected calendar day.
    pub history: DayHistory,
    /// The selected edition; always one of `history.editions`.
    pub edition: Edition,
}

impl Selection {
    /// Opens `place` on its current day.
    pub fn open(place: &'static Place, now: DateTime<Utc>) -> Option<Self> {
        let today = place.local_day(now);
        Self::build(place, today, today)
    }

    pub fn date(&self) -> NaiveDate {
        self.edition.date
    }

    /// Follows the clock past local midnight. If "today" was selected it stays selected; a
    /// historical edition stays on the same year.
    pub fn refresh_today(&mut self, now: DateTime<Utc>) {
        let today = self.place.local_day(now);
        if today == self.today {
            return;
        }
        let date = if self.date() == self.today {
            Some(today)
        } else {
            CalendarDay::from(self.date()).resolve(self.date().year(), today)
        };
        if let Some(refreshed) = date.and_then(|date| Self::build(self.place, date, today)) {
            *self = refreshed;
        }
    }

    /// Selects another edition of this day, or another calendar day. Dates in the future or before
    /// the archive begins are ignored.
    pub fn set_date(&mut self, date: NaiveDate) {
        if date > self.today || date.year() < FIRST_YEAR || date == self.date() {
            return;
        }
        if CalendarDay::from(date) == CalendarDay::from(self.date()) {
            if let Some(edition) = self.history.in_year(date.year()) {
                self.edition = edition;
            }
        } else if let Some(next) = Self::build(self.place, date, self.today) {
            *self = next;
        }
    }

    fn build(place: &'static Place, date: NaiveDate, today: NaiveDate) -> Option<Self> {
        let history = DayHistory::new(place, date.into(), today)?;
        let edition = history.in_year(date.year())?;
        Some(Self {
            place,
            today,
            history,
            edition,
        })
    }
}
