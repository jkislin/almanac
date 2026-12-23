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
    let values = average.weather.unwrap();
    assert_eq!(values.high_c, 12.0);
    assert_eq!(values.low_c, 2.0);
    assert_eq!(values.temperature(TemperatureKind::Midpoint), 7.0);
    assert_eq!(values.precip_mm, None);

    let first_day = PeriodAverage::from_days(week, january(1), |_| panic!("today is not complete"));
    assert!(first_day.weather.is_none());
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
        assert_eq!(average.weather.is_some(), count >= 5);
        if let Some(values) = average.weather {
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
fn the_archive_start_does_not_invent_december_for_winter_1965() {
    use crate::archive::Resolution;
    let span = Resolution::Season.span(FIRST_DATE);
    let average = PeriodAverage::from_days(span, span.end.succ_opt().unwrap(), |date| {
        assert!(date >= FIRST_DATE);
        Some(weather(date))
    });
    assert_eq!(span.year(), 1965);
    assert_eq!((average.observed_days, average.total_days), (59, 90));
    assert_eq!(average.minimum_days(), 63);
    assert!(average.weather.is_none());
}
