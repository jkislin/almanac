//! Summarize a span of observed daily pairs. The same rules can be used for weeks or months.

use super::{DateSpan, Weather, FIRST_DATE};
use chrono::NaiveDate;

const MIN_COVERAGE_PERCENT: usize = 70;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(crate) struct PeriodAverage {
    pub(crate) weather: Option<Weather>,
    pub(crate) observed_days: usize,
    pub(crate) total_days: usize,
    pub(crate) finished: bool,
}

impl PeriodAverage {
    pub(crate) fn from_days(
        span: DateSpan,
        today: NaiveDate,
        observations: impl FnMut(NaiveDate) -> Option<Weather>,
    ) -> Self {
        let total_days = span.len();
        let finished = span.end < today;
        let (mut high, mut low, mut count) = (0.0, 0.0, 0);
        let mut precip = Some(0.0);
        for day in span
            .days()
            .skip_while(|&date| date < FIRST_DATE)
            .take_while(|&date| date < today)
            .filter_map(observations)
        {
            high += day.high_c;
            low += day.low_c;
            precip = precip
                .zip(day.precip_mm)
                .map(|(total, amount)| total + amount);
            count += 1;
        }

        let mut average = Self {
            weather: None,
            observed_days: count,
            total_days,
            finished,
        };
        if count != 0 && (!finished || count >= average.minimum_days()) {
            average.weather = Some(Weather {
                high_c: high / count as f64,
                low_c: low / count as f64,
                // Don't present a partial sum as the total precipitation for a period.
                precip_mm: precip.filter(|_| count == total_days),
            });
        }
        average
    }

    pub(crate) fn minimum_days(self) -> usize {
        (self.total_days * MIN_COVERAGE_PERCENT).div_ceil(100)
    }
}
