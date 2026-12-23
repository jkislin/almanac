use super::*;

#[test]
fn a_centered_window_uses_calendar_years_and_does_not_invent_missing_points() {
    let readings = [
        (2026, 30.0),
        (2025, 25.0),
        (2024, 20.0),
        (2022, 10.0),
        (2021, 5.0),
    ];
    assert_eq!(
        centered_five_year_average(&readings),
        [
            (2022, 35.0 / 3.0),
            (2024, 21.25),
            (2025, 25.0),
            (2026, 25.0)
        ]
    );
}

#[test]
fn sparse_readings_do_not_produce_an_average() {
    assert!(centered_five_year_average(&[(2026, 25.0), (2024, 15.0), (2020, 5.0)]).is_empty());
    assert_eq!(mean(std::iter::empty()), None);
}
