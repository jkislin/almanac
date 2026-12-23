use super::*;
use crate::archive::{CalendarWeek, TemperatureKind};

fn january(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 1, day).unwrap()
}

fn weather(date: NaiveDate) -> Weather {
    use chrono::Datelike;
    let high_c = 10.0 + f64::from(date.day());
    Weather {
        high_c,
        low_c: high_c - 10.0,
        precip_mm: Some(1.0),
    }
}

#[test]
fn an_in_progress_week_uses_only_completed_local_days() {
    let week = CalendarWeek::from(january(1)).in_year(2026).unwrap();
    let average = PeriodAverage::from_days(week, january(4), |date| {
        assert!(date < january(4));
        Some(weather(date))
    });
    assert!(!average.finished);
    assert_eq!((average.observed_days, average.total_days), (3, 7));
    let values = average.weather(Resolution::Week).unwrap();
    assert_eq!(values.high_c, 12.0);
    assert_eq!(values.low_c, 2.0);
    assert_eq!(values.temperature(TemperatureKind::Midpoint), 7.0);
    assert_eq!(values.precip_mm, None);

    let first_day = PeriodAverage::from_days(week, january(1), |_| panic!("today is not complete"));
    assert!(first_day.weather(Resolution::Week).is_none());
    assert_eq!(first_day.observed_days, 0);
}

#[test]
fn finished_weeks_require_at_least_seventy_percent_coverage() {
    use chrono::Datelike;

    let week = CalendarWeek::from(january(1)).in_year(2026).unwrap();
    for count in [4, 5, 7] {
        let average = PeriodAverage::from_days(week, january(8), |date| {
            (date.day() <= count).then(|| weather(date))
        });
        assert!(average.finished);
        assert_eq!(average.minimum_days(), 5);
        assert_eq!(average.observed_days, count as usize);
        assert_eq!(average.weather(Resolution::Week).is_some(), count >= 5);
        if let Some(values) = average.weather(Resolution::Week) {
            assert_eq!(values.precip_mm, (count == 7).then_some(7.0));
        }
    }
    let last = CalendarWeek::all().last().unwrap();
    for (year, minimum) in [(2026, 6), (2024, 7)] {
        let span = last.in_year(year).unwrap();
        let average = PeriodAverage::from_days(span, span.end.succ_opt().unwrap(), |_| None);
        assert_eq!(average.minimum_days(), minimum);
    }
}

#[test]
fn the_archive_start_does_not_invent_december_for_winter_1931() {
    let span = Resolution::Season.span(OLDER_FIRST_DATE);
    let average = PeriodAverage::from_days(span, span.end.succ_opt().unwrap(), |date| {
        assert!(date >= OLDER_FIRST_DATE);
        Some(weather(date))
    });
    assert_eq!(span.year(), 1931);
    assert_eq!((average.observed_days, average.total_days), (59, 90));
    assert_eq!(average.minimum_days(), 63);
    assert!(average.weather(Resolution::Season).is_none());
}

#[test]
fn a_current_month_and_season_use_the_full_period_as_the_denominator() {
    let dates = |month, day| NaiveDate::from_ymd_opt(2026, month, day).unwrap();
    let december = Resolution::Month.span(dates(12, 1));
    let winter = Resolution::Season.span(dates(12, 1));
    for (day, qualifies) in [(22, false), (23, true)] {
        let average =
            PeriodAverage::from_days(december, dates(12, day), |date| Some(weather(date)));
        assert_eq!(average.minimum_days(), 22);
        assert_eq!(average.weather(Resolution::Month).is_some(), qualifies);
        assert!(!average.finished);
    }
    let average = PeriodAverage::from_days(winter, dates(12, 23), |date| Some(weather(date)));
    assert_eq!(average.minimum_days(), 63);
    assert!(average.weather(Resolution::Season).is_none());
    let with_gap = PeriodAverage::from_days(december, dates(12, 23), |date| {
        (date != dates(12, 6)).then(|| weather(date))
    });
    assert!(with_gap.weather(Resolution::Month).is_none());
}
