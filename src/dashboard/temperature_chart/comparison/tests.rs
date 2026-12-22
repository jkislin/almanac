use super::comparison_years;

#[test]
fn a_historical_year_has_three_years_on_each_side() {
    assert_eq!(comparison_years(2016, 1980..=2026), 2013..=2019);
}

#[test]
fn the_window_shifts_inward_at_both_ends_of_the_archive() {
    for selected_year in 2024..=2026 {
        assert_eq!(comparison_years(selected_year, 1980..=2026), 2020..=2026);
    }
    for selected_year in 1980..=1982 {
        assert_eq!(comparison_years(selected_year, 1980..=2026), 1980..=1986);
    }
}

#[test]
fn a_short_archive_shows_every_year_it_has() {
    assert_eq!(comparison_years(1981, 1980..=1982), 1980..=1982);
    assert_eq!(comparison_years(1980, 1980..=1980), 1980..=1980);
}
