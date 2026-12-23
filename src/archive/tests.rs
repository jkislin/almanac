use super::*;
use crate::catalog;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn place(name: &str) -> &'static Place {
    catalog::search(name, DataMode::Demo)[0]
}

#[test]
fn leap_day_uses_only_leap_years() {
    let day = CalendarDay::new(2, 29).unwrap();
    let today = date(2024, 2, 28);
    assert_eq!(day.resolve(2024, today), Some(date(2020, 2, 29)));
    assert_eq!(day.in_year(2023), None);

    let history = DayHistory::new(place("New York"), day, today).unwrap();
    assert_eq!(history.instances()[0].date, date(2020, 2, 29));
    assert_eq!(history.instances()[1].date, date(2016, 2, 29));
    assert_eq!(history.instances().last().unwrap().date, date(1968, 2, 29));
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
fn records_and_average_match_the_displayed_series() {
    let today = date(2026, 12, 20);
    let place = place("New York");
    let history = DayHistory::new(place, today.into(), today).unwrap();

    let baseline: Vec<_> = history
        .instances()
        .iter()
        .filter(|instance| BASELINE_YEARS.contains(&instance.year()))
        .collect();
    let average_high = baseline.iter().map(|e| e.weather.high_c).sum::<f64>() / 30.0;
    assert_eq!(history.baseline.unwrap().instance_count, 30);
    assert_eq!(history.baseline.unwrap().high.average_c, average_high);
    assert_eq!(history.instances().first().unwrap().year(), 2026);
    assert_eq!(history.instances().last().unwrap().year(), 1965);
    assert_eq!(
        history.in_year(2026).unwrap().weather,
        demo_weather::generate(place, today)
    );

    let records = history.records;
    for instance in history.instances() {
        let weather = instance.weather;
        assert!(weather.high_c >= weather.low_c);
        assert!(
            (records.lowest_high.weather.high_c..=records.highest_high.weather.high_c)
                .contains(&weather.high_c)
        );
        assert!(
            (records.lowest_low.weather.low_c..=records.highest_low.weather.low_c)
                .contains(&weather.low_c)
        );
        assert!(weather.precip_mm.unwrap() >= 0.0);
    }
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
    let today = date(1985, 6, 1);
    let history = DayHistory::new(place("New York"), today.into(), today).unwrap();
    assert_eq!(history.instances().len(), 21);
    assert!(history.baseline.is_none());
    assert_eq!(history.historical_baseline.unwrap().instance_count, 15);
}

#[test]
fn each_temperature_record_points_to_the_correct_extreme_and_year() {
    let today = date(2026, 8, 17);
    let history = DayHistory::new(place("Saranac Lake, NY"), today.into(), today).unwrap();
    let mut by_high = history.instances().to_vec();
    let mut by_low = history.instances().to_vec();
    by_high.sort_by(|left, right| left.weather.high_c.total_cmp(&right.weather.high_c));
    by_low.sort_by(|left, right| left.weather.low_c.total_cmp(&right.weather.low_c));

    let records = history.records;
    assert_eq!(records.highest_high.date, by_high.last().unwrap().date);
    assert_eq!(records.lowest_high.date, by_high[0].date);
    assert_eq!(records.highest_low.date, by_low.last().unwrap().date);
    assert_eq!(records.lowest_low.date, by_low[0].date);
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
