//! What the user is looking at: a city, today's date there, and one instance of its day history.

use crate::{
    archive::{CalendarDay, DayHistory, Instance, FIRST_YEAR},
    catalog::Place,
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};

#[cfg(test)]
mod tests;

/// The city page's state. Its selected instance always belongs to its day history.
pub(crate) struct Selection {
    place: &'static Place,
    /// Today's date in the city's time zone.
    today: NaiveDate,
    /// Every instance of the selected calendar day.
    history: DayHistory,
    /// The selected instance; always one of `history.instances`.
    instance: Instance,
}

impl Selection {
    /// Opens `place` on its current day.
    pub(crate) fn open(place: &'static Place, now: DateTime<Utc>) -> Option<Self> {
        let today = place.local_day(now);
        Self::for_date(place, today, today)
    }

    pub(crate) fn place(&self) -> &'static Place {
        self.place
    }

    pub(crate) fn today(&self) -> NaiveDate {
        self.today
    }

    pub(crate) fn history(&self) -> &DayHistory {
        &self.history
    }

    pub(crate) fn instance(&self) -> Instance {
        self.instance
    }

    pub(crate) fn date(&self) -> NaiveDate {
        self.instance.date
    }

    pub(crate) fn calendar_day(&self) -> CalendarDay {
        self.date().into()
    }

    pub(crate) fn is_today(&self) -> bool {
        self.date() == self.today
    }

    /// Follows the clock past local midnight. If "today" was selected it stays selected; a
    /// historical instance stays on the same year.
    pub(crate) fn refresh_today(&mut self, now: DateTime<Utc>) {
        let today = self.place.local_day(now);
        if today == self.today {
            return;
        }
        let date = if self.is_today() {
            Some(today)
        } else {
            self.calendar_day().resolve(self.instance.year(), today)
        };
        if let Some(refreshed) = date.and_then(|date| Self::for_date(self.place, date, today)) {
            *self = refreshed;
        }
    }

    /// Selects another instance of this day, or another calendar day. Dates in the future or before
    /// the archive begins are ignored.
    pub(crate) fn set_date(&mut self, date: NaiveDate) {
        if date > self.today || date.year() < FIRST_YEAR || date == self.date() {
            return;
        }
        if CalendarDay::from(date) == self.calendar_day() {
            if let Some(instance) = self.history.in_year(date.year()) {
                self.instance = instance;
            }
        } else if let Some(next) = Self::for_date(self.place, date, self.today) {
            *self = next;
        }
    }

    fn for_date(place: &'static Place, date: NaiveDate, today: NaiveDate) -> Option<Self> {
        let history = DayHistory::new(place, date.into(), today)?;
        let instance = history.in_year(date.year())?;
        Some(Self {
            place,
            today,
            history,
            instance,
        })
    }
}
