use super::*;
use crate::{archive::CalendarWeek, catalog, weather_data::WeatherData};
use chrono::{NaiveDate, TimeZone, Utc};

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

const CURRENT: &str = r#"{"properties":{"timestamp":"2026-01-07T19:00:00Z","temperature":{"unitCode":"wmoUnit:degC","value":70.0}}}"#;

#[test]
fn an_observed_week_prefers_noaa_uses_preliminary_gaps_and_ignores_all_forecasts() {
    let place = catalog::search("Seattle")[0];
    let today = date(2026, 1, 8);
    let mut weather = WeatherData::offline();
    weather.load_fixture(
        &place.station,
        "STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES,PRCP,PRCP_ATTRIBUTES\n\
         USW00024233,2026-01-01,10,,0,,,\n\
         USW00024233,2026-01-02,10,,0,,,\n\
         USW00024233,2026-01-03,10,,0,,,\n\
         USW00024233,2026-01-04,10,,0,,,\n",
        CURRENT,
        today,
    );
    weather.load_recent_fixture(
        place,
        r#"{"meta":{"sids":["USW00024233 6"]},"data":[
          ["2026-01-04",["104"," "],["86"," "],["M","M"]],
          ["2026-01-05",["68"," "],["50"," "],["0"," "]]]}"#,
        r#"{"properties":{"updateTime":"2026-01-06T12:00:00Z",
            "maxTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-01-06T16:00:00Z/PT12H","value":60}]},
            "minTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-01-07T03:00:00Z/PT12H","value":50}]}}}"#,
        today,
    );
    weather.load_archived_forecast_fixture(
        place,
        date(2026, 1, 7),
        Utc.with_ymd_and_hms(2026, 1, 6, 12, 0, 0).unwrap(),
        r#"{"data":[{"station":"KSEA","model":"GFS","runtime_utc":"2026-01-06T12:00:00","ftime_utc":"2026-01-08T00:00:00","n_x":104}]}"#,
    );

    let station = weather.station_weather(&place.station, today);
    for (day, source) in [
        (6, DailySource::Forecast),
        (7, DailySource::ArchivedForecast),
    ] {
        assert_eq!(
            station
                .choose(date(2026, 1, day), DailySource::Automatic)
                .unwrap()
                .temperatures()
                .source,
            source
        );
        assert!(station.observation(date(2026, 1, day)).is_none());
    }
    let span = CalendarWeek::from(date(2026, 1, 1)).in_year(2026).unwrap();
    let period = station.observed_period(span);
    assert_eq!(period.average.observed_days, 5);
    assert!(period.sources.noaa && period.sources.acis && !period.sources.area);
    let average = period.average.weather(Resolution::Week).unwrap();
    assert_eq!((average.high_c, average.low_c), (12.0, 2.0));
    assert_eq!(average.precip_mm, None);
}

#[test]
fn saranac_lake_can_keep_both_sites_visible_in_a_week_crossing_the_handoff() {
    let place = catalog::search("Saranac Lake")[0];
    let mut weather = WeatherData::offline();
    let today = date(2026, 1, 8);
    weather.load_fixture(
        &place.station,
        "STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES,PRCP,PRCP_ATTRIBUTES\n\
         USW00094740,1998-06-06,24,,14,,,\n\
         USW00094740,1998-06-07,24,,14,,0,\n",
        CURRENT,
        today,
    );
    weather.load_area_fixture(
        &place.station,
        r#"{"meta":{"sids":["SLKthr 9"]},"data":[
        ["1998-06-04",["68"," ","USC00306957"],["50"," ","USC00306957"],["0"," ","USC00306957"]],
        ["1998-06-05",["68"," ","USC00306957"],["50"," ","USC00306957"],["0"," ","USC00306957"]]
    ]}"#,
    );
    let station = weather.station_weather(&place.station, today);
    let period = station.observed_period(DateSpan {
        start: date(1998, 6, 4),
        end: date(1998, 6, 7),
    });
    assert_eq!(period.sources.site(), ObservationSite::Mixed);
    assert_eq!(period.average.observed_days, 4);
    assert_eq!(
        period.average.weather(Resolution::Week).unwrap().high_c,
        22.0
    );
    assert_eq!(
        period.average.weather(Resolution::Week).unwrap().precip_mm,
        None
    );
}
