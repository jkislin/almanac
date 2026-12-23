use super::*;
use chrono::Datelike;
use TemperatureKind::{High, Low, Midpoint};

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn instance(date: NaiveDate, high_c: f64, low_c: f64) -> Instance {
    Instance {
        year: date.year(),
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
    assert_eq!(
        day.resolve(2024, FIRST_DATE, today),
        Some(date(2020, 2, 29))
    );
    assert_eq!(day.in_year(2023), None);

    let dates: Vec<_> = day.dates_between(FIRST_DATE, today).collect();
    assert_eq!(dates[0], date(2020, 2, 29));
    assert_eq!(dates[1], date(2016, 2, 29));
    assert_eq!(dates.last(), Some(&date(1964, 2, 29)));
    let samples: Vec<_> = dates
        .into_iter()
        .map(|date| instance(date, 10.0, 0.0))
        .collect();
    let history = TemperatureHistory::from_instances(&samples).unwrap();
    assert_eq!(
        history
            .baseline_for(BaselinePeriod::Modern)
            .unwrap()
            .instance_count,
        8
    );
    assert_eq!(
        history
            .baseline_for(BaselinePeriod::Historical)
            .unwrap()
            .instance_count,
        8
    );
}

#[test]
fn archive_dates_keep_the_month_and_day_and_skip_future_dates() {
    let today = date(2026, 5, 11);
    let day = CalendarDay::from(today);
    assert_eq!(day.dates_between(FIRST_DATE, today).next(), Some(today));
    assert_eq!(
        day.dates_between(FIRST_DATE, today).last(),
        Some(date(1961, 5, 11))
    );
    assert_eq!(
        day.resolve(2016, FIRST_DATE, today),
        Some(date(2016, 5, 11))
    );

    let tomorrow = CalendarDay::new(5, 12).unwrap();
    assert_eq!(
        tomorrow.resolve(2026, FIRST_DATE, today),
        Some(date(2025, 5, 12))
    );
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
    let history = TemperatureHistory::from_instances(&samples).unwrap();
    assert_eq!(history.instance_count, 4);
    assert_eq!(history.records.range(High).1.year, 2025);
    assert_eq!(history.records.range(Low).0.year, 1965);
    let baseline = history.baseline_for(BaselinePeriod::Modern).unwrap();
    assert_eq!(baseline.instance_count, 2);
    assert_eq!(baseline.temperature(High).average_c, 20.0);
    assert_eq!(baseline.temperature(Low).average_c, 12.0);
    assert_eq!(baseline.temperature(Midpoint).average_c, 16.0);
}

#[test]
fn temperature_deviations_use_the_same_baseline_instances_as_the_averages() {
    let instance = |year, high_c, low_c| Instance {
        year,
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
        BaselinePeriod::Modern.years(),
    )
    .unwrap();
    assert_eq!(baseline.instance_count, 2);
    for (kind, mean, spread) in [(High, 20.0, 2.0), (Low, 9.0, 3.0), (Midpoint, 14.5, 2.5)] {
        let stats = baseline.temperature(kind);
        assert_eq!(stats.average_c, mean);
        assert_eq!(stats.std_dev_c, spread);
    }
}

#[test]
fn a_single_baseline_instance_has_no_temperature_spread() {
    let instance = Instance {
        year: 1991,
        weather: Weather {
            high_c: 25.0,
            low_c: 15.0,
            precip_mm: Some(0.0),
        },
    };
    let baseline = Baseline::from_instances(&[instance], BaselinePeriod::Modern.years()).unwrap();
    for kind in TemperatureKind::ALL {
        assert_eq!(baseline.temperature(kind).std_dev_c, 0.0);
    }
}

#[test]
fn the_modern_and_historical_baselines_have_independent_coverage() {
    let history = TemperatureHistory::from_instances(&[
        instance(date(1985, 6, 1), 15.0, 10.0),
        instance(date(1971, 6, 1), 19.0, 12.0),
        instance(date(1965, 6, 1), 14.0, 9.0),
    ])
    .unwrap();
    assert_eq!(history.instance_count, 3);
    assert!(history.baseline_for(BaselinePeriod::Modern).is_none());
    assert_eq!(
        history
            .baseline_for(BaselinePeriod::Historical)
            .unwrap()
            .instance_count,
        2
    );
}

#[test]
fn each_temperature_record_points_to_the_correct_extreme_and_year() {
    let history = TemperatureHistory::from_instances(&[
        instance(date(2025, 8, 17), 27.0, 14.0),
        instance(date(2016, 8, 17), 24.0, 19.0),
        instance(date(1995, 8, 17), 15.0, 11.0),
        instance(date(1965, 8, 17), 17.0, 8.0),
    ])
    .unwrap();
    let records = history.records;
    for (kind, coldest, warmest) in [
        (High, 1995, 2025),
        (Low, 1965, 2016),
        (Midpoint, 1965, 2016),
    ] {
        let (low, high) = records.range(kind);
        assert_eq!((low.year, high.year), (coldest, warmest));
    }
}

#[test]
fn no_observations_means_no_history() {
    assert!(TemperatureHistory::from_instances(&[]).is_none());
}

#[test]
fn early_wmo_and_long_term_windows_use_only_their_own_years() {
    let samples = [
        instance(date(2026, 8, 16), 30.0, 20.0),
        instance(date(1971, 8, 16), 20.0, 10.0),
        instance(date(1970, 8, 16), 14.0, 4.0),
        instance(date(1961, 8, 16), 12.0, 2.0),
        instance(date(1960, 8, 16), 10.0, 0.0),
        instance(date(1931, 8, 16), 8.0, -2.0),
    ];
    let without_older = TemperatureHistory::from_instances(&samples[..4]).unwrap();
    assert!(without_older.baseline_for(BaselinePeriod::Early).is_none());
    let archive = TemperatureHistory::from_instances(&samples).unwrap();
    for (period, count, high) in [
        (BaselinePeriod::WmoReference, 3, 46.0 / 3.0),
        (BaselinePeriod::Early, 2, 9.0),
        (BaselinePeriod::LongTerm, 2, 25.0),
    ] {
        let baseline = archive.baseline_for(period).unwrap();
        assert_eq!(baseline.instance_count, count);
        assert_eq!(baseline.temperature(High).average_c, high);
    }
}

#[test]
fn the_newest_instance_keeps_a_tied_record() {
    let weather = Weather {
        high_c: 20.0,
        low_c: 10.0,
        precip_mm: Some(0.0),
    };
    let newest = Instance {
        year: 2026,
        weather,
    };
    let older = Instance {
        year: 2025,
        weather,
    };
    let records = Records::from_instances(newest, &[older]);
    for kind in TemperatureKind::ALL {
        let (low, high) = records.range(kind);
        assert_eq!((low.year, high.year), (newest.year, newest.year));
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
