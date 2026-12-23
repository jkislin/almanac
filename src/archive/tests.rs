use super::*;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn instance(date: NaiveDate, high_c: f64, low_c: f64) -> Instance {
    Instance {
        date,
        weather: Weather {
            high_c,
            low_c,
            precip_mm: None,
        },
    }
}

#[test]
fn leap_day_uses_only_leap_years() {
    let day = CalendarDay::new(2, 29).unwrap();
    let today = date(2024, 2, 28);
    assert_eq!(day.resolve(2024, today), Some(date(2020, 2, 29)));
    assert_eq!(day.in_year(2023), None);

    let dates: Vec<_> = day.dates_through(today).collect();
    assert_eq!(dates[0], date(2020, 2, 29));
    assert_eq!(dates[1], date(2016, 2, 29));
    assert_eq!(dates.last(), Some(&date(1968, 2, 29)));
    let samples: Vec<_> = dates
        .into_iter()
        .map(|date| instance(date, 10.0, 0.0))
        .collect();
    let history = DayHistory::from_instances(&samples).unwrap();
    assert_eq!(history.baseline.unwrap().instance_count, 8);
    assert_eq!(history.historical_baseline.unwrap().instance_count, 8);
}

#[test]
fn archive_dates_keep_the_month_and_day_and_skip_future_dates() {
    let today = date(2026, 5, 11);
    let day = CalendarDay::from(today);
    assert_eq!(day.dates_through(today).next(), Some(today));
    assert_eq!(day.dates_through(today).last(), Some(date(1965, 5, 11)));
    assert_eq!(day.resolve(2016, today), Some(date(2016, 5, 11)));

    let tomorrow = CalendarDay::new(5, 12).unwrap();
    assert_eq!(tomorrow.resolve(2026, today), Some(date(2025, 5, 12)));
    assert!(CalendarDay::new(4, 31).is_none());
}

#[test]
fn records_cover_the_archive_but_the_baseline_uses_only_its_observed_years() {
    let samples = [
        instance(date(2025, 12, 20), 35.0, 17.0),
        instance(date(2020, 12, 20), 18.0, 10.0),
        instance(date(1991, 12, 20), 22.0, 14.0),
        instance(date(1965, 12, 20), 8.0, -2.0),
    ];
    let history = DayHistory::from_instances(&samples).unwrap();
    assert_eq!(history.instance_count, 4);
    assert_eq!(history.records.highest_high.year(), 2025);
    assert_eq!(history.records.lowest_low.year(), 1965);
    let baseline = history.baseline_for(BaselinePeriod::Modern).unwrap();
    assert_eq!(baseline.instance_count, 2);
    assert_eq!(baseline.high.average_c, 20.0);
    assert_eq!(baseline.low.average_c, 12.0);
}

#[test]
fn temperature_deviations_use_the_same_baseline_instances_as_the_averages() {
    let instance = |year, high_c, low_c| Instance {
        date: date(year, 2, 29),
        weather: Weather {
            high_c,
            low_c,
            precip_mm: Some(0.0),
        },
    };
    let baseline = Baseline::from_instances(
        &[
            instance(2024, 30.0, 20.0),
            instance(2020, 18.0, 6.0),
            instance(1992, 22.0, 12.0),
            instance(1988, 2.0, -6.0),
        ],
        BASELINE_YEARS,
    )
    .unwrap();
    assert_eq!(baseline.instance_count, 2);
    assert_eq!(baseline.high.average_c, 20.0);
    assert_eq!(baseline.high.std_dev_c, 2.0);
    assert_eq!(baseline.low.average_c, 9.0);
    assert_eq!(baseline.low.std_dev_c, 3.0);
}

#[test]
fn a_single_baseline_instance_has_no_temperature_spread() {
    let instance = Instance {
        date: date(1991, 8, 17),
        weather: Weather {
            high_c: 25.0,
            low_c: 15.0,
            precip_mm: Some(0.0),
        },
    };
    let baseline = Baseline::from_instances(&[instance], BASELINE_YEARS).unwrap();
    assert_eq!(baseline.high.std_dev_c, 0.0);
    assert_eq!(baseline.low.std_dev_c, 0.0);
}

#[test]
fn the_modern_and_historical_baselines_have_independent_coverage() {
    let history = DayHistory::from_instances(&[
        instance(date(1985, 6, 1), 15.0, 10.0),
        instance(date(1971, 6, 1), 19.0, 12.0),
        instance(date(1965, 6, 1), 14.0, 9.0),
    ])
    .unwrap();
    assert_eq!(history.instance_count, 3);
    assert!(history.baseline.is_none());
    assert_eq!(history.historical_baseline.unwrap().instance_count, 2);
}

#[test]
fn each_temperature_record_points_to_the_correct_extreme_and_year() {
    let history = DayHistory::from_instances(&[
        instance(date(2025, 8, 17), 27.0, 14.0),
        instance(date(2016, 8, 17), 24.0, 19.0),
        instance(date(1995, 8, 17), 15.0, 11.0),
        instance(date(1965, 8, 17), 17.0, 8.0),
    ])
    .unwrap();
    let records = history.records;
    assert_eq!(records.highest_high.year(), 2025);
    assert_eq!(records.lowest_high.year(), 1995);
    assert_eq!(records.highest_low.year(), 2016);
    assert_eq!(records.lowest_low.year(), 1965);
}

#[test]
fn no_observations_means_no_history() {
    assert!(DayHistory::from_instances(&[]).is_none());
}

#[test]
fn the_newest_instance_keeps_a_tied_record() {
    let weather = Weather {
        high_c: 20.0,
        low_c: 10.0,
        precip_mm: Some(0.0),
    };
    let newest = Instance {
        date: date(2026, 8, 17),
        weather,
    };
    let older = Instance {
        date: date(2025, 8, 17),
        weather,
    };
    let records = Records::from_instances(newest, &[older]);
    for record in [
        records.highest_high,
        records.lowest_high,
        records.highest_low,
        records.lowest_low,
    ] {
        assert_eq!(record.date, newest.date);
    }
}

#[test]
fn temperature_differences_do_not_add_the_fahrenheit_offset() {
    assert_eq!(Units::Imperial.format_temperature(0.0), "32°F");
    assert_eq!(Units::Imperial.round_temperature_difference(5.0), 9);
    assert_eq!(Units::Metric.round_temperature_difference(-3.0), -3);
    assert_eq!(Units::Imperial.format_precipitation(25.4), "1.00 in");
    assert_eq!(Units::Metric.format_precipitation(25.4), "25.4 mm");
}
