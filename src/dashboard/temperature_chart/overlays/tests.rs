use super::*;
use crate::archive::Weather;
use chrono::NaiveDate;

fn instance(year: i32, high_c: f64, low_c: f64) -> Instance {
    Instance {
        date: NaiveDate::from_ymd_opt(year, 8, 16).unwrap(),
        weather: Weather {
            high_c,
            low_c,
            precip_mm: None,
        },
    }
}

#[test]
fn a_centered_window_uses_calendar_years_and_does_not_invent_missing_points() {
    let readings = [
        instance(2026, 30.0, 19.0),
        instance(2025, 25.0, 12.0),
        instance(2024, 20.0, 8.0),
        instance(2022, 10.0, 3.0),
        instance(2021, 5.0, -2.0),
    ];
    let [highs, lows] = centered_five_year_averages(&readings);
    assert_eq!(
        highs,
        [
            (2022, 35.0 / 3.0),
            (2024, 21.25),
            (2025, 25.0),
            (2026, 25.0)
        ]
    );
    assert_eq!(
        lows,
        [(2022, 3.0), (2024, 10.5), (2025, 13.0), (2026, 13.0)]
    );
}

#[test]
fn sparse_readings_do_not_produce_an_average() {
    let readings = [
        instance(2026, 25.0, 10.0),
        instance(2024, 15.0, 5.0),
        instance(2020, 5.0, -1.0),
    ];
    let [highs, lows] = centered_five_year_averages(&readings);
    assert!(highs.is_empty() && lows.is_empty());
}
