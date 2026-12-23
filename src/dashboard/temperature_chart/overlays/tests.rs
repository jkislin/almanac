use super::*;
use crate::archive::{DayHistory, Instance, Weather};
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
fn the_two_baselines_use_their_own_inclusive_periods() {
    let history = DayHistory::from_instances(&[
        instance(2021, 50.0, 40.0),
        instance(2020, 30.0, 20.0),
        instance(2000, 24.0, 12.0),
        instance(1990, 8.0, 2.0),
        instance(1971, 10.0, 4.0),
        instance(1970, -2.0, -10.0),
    ])
    .unwrap();
    let view = HistoryView {
        archive: Some(&history),
        comparison_period: BaselinePeriod::Historical,
        historical_ready: true,
    };
    let mut overlays = ChartOptions::default();
    assert!(ReferenceLines::new(view, overlays)
        .0
        .iter()
        .all(Option::is_none));
    overlays.set(ChartLayer::Baseline(BaselinePeriod::Modern), true);
    overlays.set(ChartLayer::Baseline(BaselinePeriod::Historical), true);
    let [modern, older] = ReferenceLines::new(view, overlays).0.map(Option::unwrap);
    assert_eq!(modern.instance_count, 2);
    assert_eq!(modern.temperature(TemperatureKind::High).average_c, 27.0);
    assert_eq!(modern.temperature(TemperatureKind::Low).average_c, 16.0);
    assert_eq!(
        modern.temperature(TemperatureKind::Midpoint).average_c,
        21.5
    );
    assert_eq!(older.instance_count, 3);
    assert_eq!(older.temperature(TemperatureKind::High).average_c, 14.0);
    assert_eq!(older.temperature(TemperatureKind::Low).average_c, 6.0);
    assert_eq!(older.temperature(TemperatureKind::Midpoint).average_c, 10.0);
}

#[test]
fn the_earlier_overlay_can_wait_for_area_history_without_hiding_the_modern_one() {
    let history = DayHistory::from_instances(&[instance(1999, 20.0, 10.0)]).unwrap();
    let view = HistoryView {
        archive: Some(&history),
        comparison_period: BaselinePeriod::Historical,
        historical_ready: false,
    };
    let mut overlays = ChartOptions::default();
    overlays.set(ChartLayer::Baseline(BaselinePeriod::Modern), true);
    overlays.set(ChartLayer::Baseline(BaselinePeriod::Historical), true);
    let [modern, older] = ReferenceLines::new(view, overlays).0;
    assert!(modern.is_some());
    assert!(older.is_none());
    assert!(view.comparison().is_none()); // Never substitute the other period for a missing baseline.
}
