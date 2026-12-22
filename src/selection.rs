//! The city and date the user is looking at, whether or not weather data are available.

use crate::{
    archive::{CalendarDay, DailySource, DataMode, DayHistory, Instance, FIRST_YEAR},
    catalog::Place,
    weather_data::{DailyReports, FORECAST_DAYS},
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
    pub(crate) date: NaiveDate,
    pub(crate) history: &'a DayHistory,
    pub(crate) reports: DailyReports<'a>,
}

impl ArchiveDay<'_> {
    pub(crate) fn date(&self) -> NaiveDate {
        self.date
    }

    pub(crate) fn calendar_day(&self) -> CalendarDay {
        self.date().into()
    }

    pub(crate) fn instance(&self) -> Option<Instance> {
        self.history.in_year(self.date.year())
    }

    pub(crate) fn is_preliminary(&self, date: NaiveDate) -> bool {
        self.reports
            .observed(date)
            .is_some_and(|(_, source)| source == DailySource::Acis)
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

    pub(crate) fn archive_day<'a>(
        &self,
        history: &'a DayHistory,
        reports: DailyReports<'a>,
    ) -> ArchiveDay<'a> {
        ArchiveDay {
            date: self.date,
            history,
            reports,
        }
    }

    pub(crate) fn demo_day(&self) -> Option<ArchiveDay<'_>> {
        self.history
            .as_ref()
            .map(|history| self.archive_day(history, DailyReports::default()))
    }

    pub(crate) fn observed_history(&self, reports: DailyReports<'_>) -> Option<DayHistory> {
        DayHistory::from_readings(self.date.into(), self.today.pred_opt()?, |date| {
            reports.observed(date).map(|(weather, _)| weather)
        })
    }

    pub(crate) fn is_today(&self) -> bool {
        self.date() == self.today
    }

    pub(crate) fn is_future(&self) -> bool {
        self.date > self.today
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
        } else if self.date > Self::last_allowed_date(today, mode) {
            self.date = CalendarDay::from(self.date)
                .resolve(self.date.year(), today)
                .unwrap_or(today);
        }
        self.today = today;
        self.update_history(mode);
    }

    /// Selects a date without regenerating the archive when only the year changes.
    /// Only Real mode can open dates in the seven-day forecast window.
    pub(crate) fn set_date(&mut self, date: NaiveDate, mode: DataMode) {
        if date > Self::last_allowed_date(self.today, mode)
            || date.year() < FIRST_YEAR
            || date == self.date()
        {
            return;
        }
        let same_day = CalendarDay::from(date) == CalendarDay::from(self.date);
        self.date = date;
        if !same_day {
            self.update_history(mode);
        }
    }

    fn last_allowed_date(today: NaiveDate, mode: DataMode) -> NaiveDate {
        if mode == DataMode::Real {
            today.checked_add_signed(FORECAST_DAYS).unwrap_or(today)
        } else {
            today
        }
    }

    /// Rebuild the archive for the selected day without changing the city or date.
    pub(crate) fn update_history(&mut self, mode: DataMode) {
        if mode == DataMode::Demo && self.is_future() {
            self.date = self.today;
        }
        self.history = match mode {
            DataMode::Real => None, // The station cache supplies observed reports separately.
            DataMode::Demo => DayHistory::new(self.place, self.date.into(), self.today),
        };
    }
}
