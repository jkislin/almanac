//! The city and date the user is looking at, whether or not weather data are available.

use crate::{
    archive::{CalendarDay, DailyArchive, DataMode, DayHistory, Instance, FIRST_YEAR},
    catalog::Place,
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};

#[cfg(test)]
mod tests;

pub(crate) struct Selection {
    place: &'static Place,
    /// Today's date in the city's time zone.
    today: NaiveDate,
    date: NaiveDate,
    history: Option<DayHistory>,
}

/// A calendar day's history. The selected year may not have a daily report, especially Today.
pub(crate) struct ArchiveDay<'a> {
    today: NaiveDate,
    pub(crate) date: NaiveDate,
    pub(crate) history: &'a DayHistory,
}

impl ArchiveDay<'_> {
    pub(crate) fn date(&self) -> NaiveDate {
        self.date
    }

    pub(crate) fn calendar_day(&self) -> CalendarDay {
        self.date().into()
    }

    pub(crate) fn is_today(&self) -> bool {
        self.date() == self.today
    }

    pub(crate) fn instance(&self) -> Option<Instance> {
        self.history.in_year(self.date.year())
    }
}

impl Selection {
    /// Opens `place` on its current day.
    pub(crate) fn open(place: &'static Place, now: DateTime<Utc>, mode: DataMode) -> Self {
        let today = place.local_day(now);
        let mut selection = Self {
            place,
            today,
            date: today,
            history: None,
        };
        selection.update_history(mode);
        selection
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

    pub(crate) fn archive_day<'a>(&self, history: &'a DayHistory) -> ArchiveDay<'a> {
        ArchiveDay {
            today: self.today,
            date: self.date,
            history,
        }
    }

    pub(crate) fn demo_day(&self) -> Option<ArchiveDay<'_>> {
        self.history
            .as_ref()
            .map(|history| self.archive_day(history))
    }

    pub(crate) fn observed_history(&self, readings: &DailyArchive) -> Option<DayHistory> {
        DayHistory::from_readings(self.date.into(), self.today.pred_opt()?, |date| {
            readings.get(&date).copied()
        })
    }

    pub(crate) fn is_today(&self) -> bool {
        self.date() == self.today
    }

    /// Follows the clock past local midnight. If "today" was selected it stays selected; a
    /// historical date stays on the same year.
    pub(crate) fn refresh_today(&mut self, now: DateTime<Utc>, mode: DataMode) {
        let today = self.place.local_day(now);
        if today == self.today {
            return;
        }
        if self.is_today() {
            self.date = today;
        } else if self.date > today {
            self.date = CalendarDay::from(self.date)
                .resolve(self.date.year(), today)
                .unwrap_or(today);
        }
        self.today = today;
        self.update_history(mode);
    }

    /// Selects a date without regenerating the archive when only the year changes.
    /// Dates in the future or before the archive begins are ignored.
    pub(crate) fn set_date(&mut self, date: NaiveDate, mode: DataMode) {
        if date > self.today || date.year() < FIRST_YEAR || date == self.date() {
            return;
        }
        let same_day = CalendarDay::from(date) == CalendarDay::from(self.date);
        self.date = date;
        if !same_day {
            self.update_history(mode);
        }
    }

    /// Rebuild the archive for the selected day without changing the city or date.
    pub(crate) fn update_history(&mut self, mode: DataMode) {
        self.history = match mode {
            DataMode::Real => None, // The station cache supplies observed reports separately.
            DataMode::Demo => DayHistory::new(self.place, self.date.into(), self.today),
        };
    }
}
