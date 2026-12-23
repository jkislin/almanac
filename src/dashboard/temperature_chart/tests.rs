use super::{
    forecast_legend, Axes, HistoryEntries, Overlay, Overlays, ReferenceLines,
    FORECAST_DIAMOND_RADIUS,
};
use crate::{
    archive::DataMode,
    catalog,
    selection::Selection,
    theme::{self, Palette},
    weather_data::{DailySource, WeatherData},
};
use chrono::{NaiveDate, TimeZone, Utc};
use eframe::egui::{pos2, vec2, CentralPanel, Context, Rect, Shape};

#[test]
fn picking_a_year_inverts_the_horizontal_scale() {
    let area = Rect::from_min_max(pos2(40.0, 20.0), pos2(640.0, 220.0));
    let axes = Axes::new(area, 1980..=2026, -20.0..=35.0);
    for year in 1980..=2026 {
        assert_eq!(axes.year_at(axes.year_x(year)), year);
    }
    assert!(axes.temperature_y(-20.0) > axes.temperature_y(35.0));
}

#[test]
fn a_single_instance_is_centered() {
    let area = Rect::from_min_max(pos2(40.0, 20.0), pos2(640.0, 220.0));
    let axes = Axes::new(area, 1980..=1980, 0.0..=20.0);
    assert_eq!(axes.year_x(1980), area.center().x);
    assert_eq!(axes.year_at(area.left()), 1980);
    assert_eq!(axes.year_at(area.right()), 1980);
}

#[test]
fn the_forecast_legend_draws_a_diamond_with_room_for_its_outline() {
    let ctx = Context::default();
    theme::install(&ctx);
    let output = ctx.run(Default::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| forecast_legend(ui, theme::colors(ui)));
    });
    let marker = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Path(path) if path.closed && path.points.len() == 4 => Some(path),
            _ => None,
        })
        .unwrap();
    let center = marker.visual_bounding_rect().center();
    let radius = FORECAST_DIAMOND_RADIUS;
    for offset in [
        vec2(-radius, 0.0),
        vec2(0.0, -radius),
        vec2(radius, 0.0),
        vec2(0.0, radius),
    ] {
        assert!(marker
            .points
            .iter()
            .any(|point| point.distance(center + offset) < 0.01));
    }
    assert_eq!(marker.fill, Palette::LIGHT.card);
}

#[test]
fn a_forecast_inside_the_baseline_is_an_entry_but_not_an_observation() {
    let place = catalog::search("Seattle", DataMode::Real)[0];
    let now = Utc.with_ymd_and_hms(2026, 8, 16, 20, 0, 0).unwrap();
    let selection = Selection::open(place, now, DataMode::Real);
    let today = selection.today();
    let station = place.station().unwrap();
    let mut weather = WeatherData::offline();
    weather.load_fixture(
        station,
        "STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES,PRCP,PRCP_ATTRIBUTES\n\
         USW00024233,2016-08-16,22,,14,,,\n\
         USW00024233,2018-08-16,20,,10,,,\n",
        r#"{"properties":{"timestamp":"2026-08-16T19:00:00Z","temperature":{"unitCode":"wmoUnit:degC","value":26.0}}}"#,
        today.pred_opt().unwrap(),
    );
    weather.load_archived_forecast_fixture(
        place,
        NaiveDate::from_ymd_opt(2017, 8, 16).unwrap(),
        Utc.with_ymd_and_hms(2017, 8, 15, 12, 0, 0).unwrap(),
        r#"{"data":[{"station":"KSEA","model":"GFS","runtime_utc":"2017-08-15T12:00:00","ftime_utc":"2017-08-17T00:00:00","n_x":104}]}"#,
    );

    let (display, history) =
        HistoryEntries::real(&selection, &weather.station_weather(station, today));
    let forecast = display.in_year(2017).unwrap().reading;
    assert_eq!(forecast.source, DailySource::ArchivedForecast);
    assert_eq!(forecast.high_c, Some(40.0));
    assert!(display.in_year(2026).is_none()); // The latest observation is not a daily report.

    let history = history.as_ref().unwrap();
    assert_eq!(history.instances().len(), 2);
    assert_eq!(history.records.highest_high.weather.high_c, 22.0);
    let baseline = history.baseline.unwrap();
    assert_eq!(baseline.instance_count, 2);
    assert_eq!(baseline.high.average_c, 21.0);
    assert_eq!(baseline.low.average_c, 12.0);
    let mut overlays = Overlays::default();
    overlays.set(Overlay::Baseline, true);
    overlays.set(Overlay::RollingAverage, true);
    let lines = ReferenceLines::new(Some(history), overlays);
    assert!(!lines.no_baseline(overlays));
    assert!(lines.no_rolling_average(overlays));
}

#[test]
fn a_same_day_forecast_across_new_year_is_included_while_viewing_an_older_year() {
    let place = catalog::search("Seattle", DataMode::Real)[0];
    let now = Utc.with_ymd_and_hms(2027, 1, 1, 2, 0, 0).unwrap();
    let mut selection = Selection::open(place, now, DataMode::Real);
    let today = selection.today();
    assert_eq!(today, NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
    let older = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    selection.set_date(older, DataMode::Real);
    let mut weather = WeatherData::offline();
    weather.load_recent_fixture(
        place,
        r#"{"meta":{"sids":["USW00024233 6"]},"data":[]}"#,
        r#"{"properties":{"updateTime":"2027-01-01T01:00:00Z",
            "maxTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2027-01-01T16:00:00Z/PT12H","value":10}]},
            "minTemperature":{"uom":"wmoUnit:degC","values":[]}}}"#,
        today,
    );

    let station = weather.station_weather(place.station().unwrap(), today);
    let (display, history) = HistoryEntries::real(&selection, &station);
    assert_eq!(display.date(), older);
    assert_eq!(display.years(), 2026..=2027);
    assert!(display.in_year(2026).is_none());
    let forecast = display.in_year(2027).unwrap();
    assert_eq!(forecast.date, today.succ_opt().unwrap());
    assert_eq!(forecast.reading.source, DailySource::Forecast);
    assert!(history.is_none());
}
