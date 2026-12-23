//! Range-track behavior shared by the day and week cards.

use super::*;

#[test]
fn the_green_band_follows_the_mean_and_deviation() {
    let scale = RangeScale::new(-10.0, 30.0);
    let stats = TemperatureBaseline {
        average_c: 4.0,
        std_dev_c: 5.0,
    };
    let stops = scale.gradient_stops(Some(stats));

    assert_eq!(
        stops.iter().map(|&(_, color)| color).collect::<Vec<_>>(),
        [ICY_BLUE, TURQUOISE, GREEN, GREEN, YELLOW, ORANGE, BLOOD_RED,]
    );
    assert_eq!(stops[2].0, scale.fraction_at(-1.0));
    assert_eq!(stops[3].0, scale.fraction_at(9.0));
    assert!(stops.windows(2).all(|pair| pair[0].0 < pair[1].0));
}

#[test]
fn a_deviation_boundary_outside_the_range_leaves_no_tail_to_color() {
    let scale = RangeScale::new(0.0, 20.0);
    let below = TemperatureBaseline {
        average_c: 3.0,
        std_dev_c: 4.0,
    };
    let above = TemperatureBaseline {
        average_c: 17.0,
        std_dev_c: 4.0,
    };

    assert_eq!(
        scale.gradient_stops(Some(below)).first(),
        Some(&(0.0, GREEN))
    );
    assert_eq!(
        scale.gradient_stops(Some(above)).last(),
        Some(&(1.0, GREEN))
    );
}

#[test]
fn the_track_does_not_invent_a_green_band_without_a_spread() {
    let scale = RangeScale::new(0.0, 20.0);
    let no_spread = TemperatureBaseline {
        average_c: 10.0,
        std_dev_c: 0.0,
    };
    let endpoints = [(0.0, ICY_BLUE), (1.0, BLOOD_RED)];
    assert_eq!(scale.gradient_stops(None), endpoints);
    assert_eq!(scale.gradient_stops(Some(no_spread)), endpoints);
    assert_eq!(RangeScale::new(10.0, 10.0).fraction_at(10.0), 0.5);
}
