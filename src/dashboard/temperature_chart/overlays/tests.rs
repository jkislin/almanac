use super::*;
use crate::archive::{Instance, TemperatureHistory, Weather};

fn instance(year: i32, high_c: f64, low_c: f64) -> Instance {
    Instance {
        year,
        weather: Weather { high_c, low_c },
    }
}

#[test]
fn midpoint_readings_and_the_modern_baseline_are_enabled_by_default() {
    let options = ChartOptions::default();
    for kind in TemperatureKind::ALL {
        assert_eq!(
            options.enabled(ChartLayer::Temperature(kind)),
            kind == TemperatureKind::Midpoint
        );
    }
    for period in BaselinePeriod::ALL {
        assert_eq!(
            options.enabled(ChartLayer::Baseline(period)),
            period == BaselinePeriod::Modern
        );
    }
    assert!(options.enabled(ChartLayer::PeriodReadings));
}

#[test]
fn all_four_overlays_use_their_own_baselines() {
    let history = TemperatureHistory::from_instances(&[
        instance(2021, 50.0, 40.0),
        instance(2020, 30.0, 20.0),
        instance(2000, 24.0, 12.0),
        instance(1990, 8.0, 2.0),
        instance(1971, 10.0, 4.0),
        instance(1961, 6.0, 0.0),
        instance(1960, 5.0, -3.0),
        instance(1931, 7.0, -1.0),
    ])
    .unwrap();
    let view = HistoryView {
        archive: Some(&history),
        comparison_period: BaselinePeriod::Modern,
        older_status: OlderStatus::Loaded,
        area_ready: true,
        station_archive_ready: true,
    };
    let mut overlays = ChartOptions::default();
    for period in BaselinePeriod::ALL {
        overlays.set(ChartLayer::Baseline(period), true);
    }
    let lines = ReferenceLines::new(view, overlays);
    for (baseline, (count, high, low, midpoint)) in lines.0.into_iter().zip([
        (2, 27.0, 16.0, 21.5),
        (3, 8.0, 2.0, 5.0),
        (2, 6.0, -2.0, 2.0),
        (7, 90.0 / 7.0, 34.0 / 7.0, 62.0 / 7.0),
    ]) {
        let baseline = baseline.unwrap();
        assert_eq!(baseline.instance_count, count);
        assert_eq!(baseline.temperature(TemperatureKind::High).average_c, high);
        assert_eq!(baseline.temperature(TemperatureKind::Low).average_c, low);
        assert_eq!(
            baseline.temperature(TemperatureKind::Midpoint).average_c,
            midpoint
        );
    }
}

#[test]
fn the_custom_overlay_waits_for_an_older_archive_check_without_hiding_the_modern_one() {
    let history = TemperatureHistory::from_instances(&[instance(1999, 20.0, 10.0)]).unwrap();
    let mut view = HistoryView {
        archive: Some(&history),
        comparison_period: BaselinePeriod::Custom,
        older_status: OlderStatus::NotRequested,
        area_ready: true,
        station_archive_ready: true,
    };
    let mut overlays = ChartOptions::default();
    overlays.set(ChartLayer::Baseline(BaselinePeriod::Custom), true);
    for status in [
        OlderStatus::NotRequested,
        OlderStatus::Queued,
        OlderStatus::Loading,
        OlderStatus::Failed,
    ] {
        view.older_status = status;
        let [modern, _, _, custom] = ReferenceLines::new(view, overlays).0;
        assert!(modern.is_some());
        assert!(custom.is_none(), "{status:?}");
        assert!(view.comparison().is_none());
    }

    // A successful empty response is different from a failed or unmade request.
    view.older_status = OlderStatus::Empty;
    assert!(view.baseline(BaselinePeriod::Early).is_none());
    assert_eq!(view.comparison().unwrap().instance_count, 1);
}

#[test]
fn the_custom_baseline_waits_for_the_regular_station_and_area_archives() {
    let history = TemperatureHistory::from_instances(&[
        instance(2000, 20.0, 10.0),
        instance(1950, 10.0, 0.0),
    ])
    .unwrap();
    for (area_ready, station_archive_ready) in [(false, true), (true, false), (true, true)] {
        let view = HistoryView {
            archive: Some(&history),
            comparison_period: BaselinePeriod::Custom,
            older_status: OlderStatus::Loaded,
            area_ready,
            station_archive_ready,
        };
        assert_eq!(
            view.comparison().is_some(),
            area_ready && station_archive_ready
        );
        assert!(view.baseline(BaselinePeriod::Early).is_some());
    }
}
