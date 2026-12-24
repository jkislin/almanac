use super::*;
use crate::{archive::Weather, catalog};
use chrono::TimeZone;

mod area;
mod cache;

fn date(year: i32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, 8, day).unwrap()
}

fn seattle() -> &'static Station {
    &catalog::search("Seattle")[0].station
}

#[test]
fn parses_metric_daily_summaries_without_inventing_missing_measurements() {
    let csv = r#""STATION","DATE","TMAX","TMAX_ATTRIBUTES","TMIN","TMIN_ATTRIBUTES"
"USW00024233","2025-08-15","20.0",",,W","16.1",",,W"
"USW00024233","2025-08-16","23.3",",,W","15.0",",,W"
"USW00024233","2025-08-17","22.0",",X,W","16.0",",,W"
"USW00024233","2025-08-18","22.0",",,W","",""
"USW00024233","2025-08-19","22.0",",,W","-9999",""
"USW00024233","2025-08-20","15.0",",,W","20.0",",,W"
"USW00024233","2025-08-21","22.0",",,W","16.0",",,W"
"#;
    let days = noaa::parse(csv.as_bytes(), seattle(), date(2025, 20)).unwrap();
    assert_eq!(
        days,
        DailyArchive::from([
            (
                date(2025, 15),
                Weather {
                    high_c: 20.0,
                    low_c: 16.1
                }
            ),
            (
                date(2025, 16),
                Weather {
                    high_c: 23.3,
                    low_c: 15.0
                }
            ),
        ])
    );
    let another_station = &catalog::search("Miami")[0].station;
    assert!(noaa::parse(csv.as_bytes(), another_station, date(2025, 20)).is_err());
}

#[test]
fn rejects_an_http_success_body_that_is_not_the_daily_csv() {
    let html = "<html>Service temporarily unavailable</html>";
    assert!(noaa::parse(html.as_bytes(), seattle(), date(2025, 16)).is_err());
}

#[test]
fn the_regular_noaa_archive_starts_in_1961() {
    let csv = "STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES\n\
        USW00024233,1960-12-31,10,,5,\n\
        USW00024233,1961-01-01,10,,5,\n";
    let days = noaa::parse(csv.as_bytes(), seattle(), date(2025, 16)).unwrap();
    assert_eq!(
        days.keys().copied().collect::<Vec<_>>(),
        [crate::archive::FIRST_DATE]
    );
}

#[test]
fn an_nws_observation_requires_the_right_station_timestamp_and_units() {
    let json = r#"{"properties":{"stationId":"KSEA","station":"https://api.weather.gov/stations/KSEA","timestamp":"2026-08-16T18:35:00-07:00","temperature":{"unitCode":"wmoUnit:degC","value":16.1}}}"#;
    let received_at = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    let parse = |text: &str| nws::parse(text.as_bytes(), seattle().nws_id, received_at);
    let observation = parse(json).unwrap();
    assert_eq!(
        observation.reported_at,
        Utc.with_ymd_and_hms(2026, 8, 17, 1, 35, 0).unwrap()
    );
    assert_eq!(observation.temperature_c, 16.1);
    let url_only = json.replace(r#""stationId":"KSEA","#, "");
    assert!(parse(&url_only).is_ok());
    for malformed in [
        json.replace("16.1", "null"),
        json.replace("degC", "degF"),
        json.replace("18:35:00-07:00", "bad"),
        json.replace("18:35:00-07:00", "19:01:00-07:00"),
        json.replace("KSEA", "KMIA"),
        json.replace("stations/KSEA", "stations/KMIA"),
        url_only.replace(r#""station":"https://api.weather.gov/stations/KSEA","#, ""),
    ] {
        assert!(parse(&malformed).is_err());
    }
}

#[test]
fn recent_station_data_keep_the_exact_site_skip_missing_and_yield_to_noaa() {
    let response = r#"{"meta":{"sids":["USW00024233 6","KSEA 5"]},"data":[
        ["2026-08-13",["80"," "],["60"," "]],
        ["2026-08-14",["77"," "],["59"," "]],
        ["2026-08-15",["78"," "],["62"," "]],
        ["2026-08-16",["M","M"],["63"," "]],
        ["2026-08-17",["84"," "],["63"," "]]]}"#;
    let acis = acis::parse(response.as_bytes(), seattle(), date(2026, 17)).unwrap();
    assert_eq!(acis.len(), 3);
    assert_eq!(
        acis[&date(2026, 14)],
        Weather {
            high_c: 25.0,
            low_c: 15.0
        }
    );
    assert!(
        acis::parse(
            response.replace("USW00024233", "USW00094728").as_bytes(),
            seattle(),
            date(2026, 17)
        )
        .is_err()
    );

    let official = Weather {
        high_c: 20.0,
        low_c: 10.0,
    };
    let feeds = StationFeeds {
        archive: Feed {
            value: Some(DailyArchive::from([(date(2026, 13), official)])),
            ..Feed::default()
        },
        recent: Feed {
            value: Some(acis),
            ..Feed::default()
        },
        ..StationFeeds::default()
    };
    let station = StationWeather {
        station: seattle(),
        today: date(2026, 17),
        feeds: Some(&feeds),
        online: false,
        older_pending: None,
    };
    let reading = |day| {
        station
            .choose(date(2026, day), DailySource::Automatic)
            .map(DailyReading::temperatures)
    };
    assert_eq!(
        reading(13).map(|reading| (reading.high_c, reading.source)),
        Some((Some(official.high_c), DailySource::Noaa))
    );
    assert_eq!(
        reading(14).map(|reading| reading.source),
        Some(DailySource::Acis)
    );
    assert!(reading(16).is_none());
}

#[test]
fn the_point_forecast_pairs_the_day_with_its_following_night() {
    let response = r#"{"properties":{"updateTime":"2026-08-16T16:00:00Z",
        "maxTemperature":{"uom":"wmoUnit:degF","values":[
            {"validTime":"2026-08-16T09:00:00-07:00/PT11H","value":77},
            {"validTime":"2026-08-17T14:00:00Z/PT12H","value":null}]},
        "minTemperature":{"uom":"wmoUnit:degC","values":[
            {"validTime":"2026-08-16T09:00:00-07:00/PT1H","value":4},
            {"validTime":"2026-08-17T02:00:00Z/PT14H","value":15},
            {"validTime":"2026-08-18T02:00:00Z/PT14H","value":13}]}}}"#;
    let forecast = forecast::parse(response.as_bytes(), chrono_tz::America::Los_Angeles).unwrap();
    let day = forecast.reading(date(2026, 16)).unwrap();
    assert_eq!(day.high.unwrap().celsius, 25.0);
    assert_eq!(day.overnight_low.unwrap().celsius, 15.0);
    assert_eq!(
        forecast
            .reading(date(2026, 15))
            .unwrap()
            .overnight_low
            .unwrap()
            .celsius,
        4.0
    );
    let next = forecast.reading(date(2026, 17)).unwrap();
    assert!(next.high.is_none());
    assert_eq!(next.overnight_low.unwrap().celsius, 13.0);
}

#[test]
fn the_archived_forecast_requires_the_requested_station_run_and_local_day() {
    let response = r#"{"data":[
        {"station":"KSEA","model":"GFS","runtime_utc":"2026-08-14T12:00:00.000","ftime_utc":"2026-08-15T12:00:00.000","n_x":59},
        {"station":"KSEA","model":"GFS","runtime_utc":"2026-08-14T12:00:00.000","ftime_utc":"2026-08-16T00:00:00.000","n_x":77},
        {"station":"KSEA","model":"GFS","runtime_utc":"2026-08-14T12:00:00.000","ftime_utc":"2026-08-16T12:00:00.000","n_x":66}] }"#;
    let run = Utc.with_ymd_and_hms(2026, 8, 14, 12, 0, 0).unwrap();
    let parse = |text: &str, day, run| {
        archived_forecast::parse(
            text.as_bytes(),
            seattle(),
            day,
            chrono_tz::America::Los_Angeles,
            run,
            "https://example.com".to_owned(),
        )
    };
    let entry = parse(response, date(2026, 15), run).unwrap().unwrap();
    assert_eq!(entry.high_c, Some(25.0));
    assert_eq!(entry.morning_low_c, Some(15.0));
    assert!(parse(response, date(2026, 17), run).unwrap().is_none());
    assert!(parse(response, date(2026, 14), run).is_err());
    assert!(parse(&response.replace("KSEA", "KMIA"), date(2026, 15), run).is_err());
    assert!(parse(response, date(2026, 15), run - chrono::TimeDelta::hours(12)).is_err());
}

#[test]
fn a_forecast_that_rolls_off_the_feed_keeps_its_original_run_time() {
    let response = r#"{"properties":{"updateTime":"2026-08-16T16:00:00Z",
        "maxTemperature":{"uom":"wmoUnit:degF","values":[{"validTime":"2026-08-16T09:00:00-07:00/PT12H","value":77}]},
        "minTemperature":{"uom":"wmoUnit:degF","values":[]}}}"#;
    let updated = r#"{"properties":{"updateTime":"2026-08-17T17:00:00Z",
        "maxTemperature":{"uom":"wmoUnit:degF","values":[{"validTime":"2026-08-17T10:00:00-07:00/PT12H","value":80}]},
        "minTemperature":{"uom":"wmoUnit:degF","values":[]}}}"#;
    let zone = chrono_tz::America::Los_Angeles;
    let old = forecast::parse(response.as_bytes(), zone).unwrap();
    let mut next = forecast::parse(updated.as_bytes(), zone).unwrap();
    next.retain_recent(&old, date(2026, 17));
    let retained = next.reading(date(2026, 16)).unwrap().high.unwrap();
    assert_eq!(
        retained.issued_at,
        old.reading(date(2026, 16)).unwrap().high.unwrap().issued_at
    );
    assert_eq!(retained.celsius, 25.0);
}

#[test]
fn the_evening_grid_update_keeps_the_high_and_does_not_use_the_morning_low() {
    let earlier = r#"{"properties":{"updateTime":"2026-12-22T19:11:53+00:00",
        "maxTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-12-22T13:00:00+00:00/PT12H","value":8.333333333333334}]},
        "minTemperature":{"uom":"wmoUnit:degC","values":[
            {"validTime":"2026-12-22T13:00:00+00:00/PT1H","value":1.6666666666666667},
            {"validTime":"2026-12-23T00:00:00+00:00/PT14H","value":4.444444444444445}]}}}"#;
    let updated = r#"{"properties":{"updateTime":"2026-12-23T01:00:00+00:00",
        "maxTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-12-23T12:00:00+00:00/PT13H","value":16.1}]},
        "minTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-12-23T01:00:00+00:00/PT13H","value":5.0}]}}}"#;
    let zone = chrono_tz::America::New_York;
    let earlier = forecast::parse(earlier.as_bytes(), zone).unwrap();
    let today = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
    let original = earlier.reading(today).unwrap();
    assert_eq!(original.overnight_low.unwrap().celsius, 4.444444444444445);
    let mut updated = forecast::parse(updated.as_bytes(), zone).unwrap();
    updated.retain_recent(&earlier, today);
    let combined = updated.reading(today).unwrap();
    let high = combined.high.unwrap();
    let low = combined.overnight_low.unwrap();
    assert_eq!(high.celsius, original.high.unwrap().celsius);
    assert_eq!(high.issued_at, original.high.unwrap().issued_at);
    assert_eq!(low.celsius, 5.0);
    assert!(low.issued_at > high.issued_at);

    // The next grid update replaces the high and drops the low. Keep the low's issue time,
    // not the older high's time which was the previous update's retained value.
    let newest = r#"{"properties":{"updateTime":"2026-12-23T02:00:00Z",
        "maxTemperature":{"uom":"wmoUnit:degC","values":[{"validTime":"2026-12-22T13:00:00Z/PT12H","value":8.0}]},
        "minTemperature":{"uom":"wmoUnit:degC","values":[]}}}"#;
    let mut newest = forecast::parse(newest.as_bytes(), zone).unwrap();
    newest.retain_recent(&updated, today);
    let combined = newest.reading(today).unwrap();
    assert_eq!(combined.high.unwrap().celsius, 8.0);
    assert_eq!(combined.overnight_low.unwrap().issued_at, low.issued_at);
}

/// Opt in with `cargo test --locked live_endpoints -- --ignored`.
#[test]
#[ignore = "uses the public NOAA and NWS services"]
fn live_endpoints() {
    let weather = WeatherData::new();
    let agent = weather.agent.as_ref().unwrap();
    let through = date(2025, 16);
    for place in catalog::PLACES {
        let station = &place.station;
        let days = noaa::fetch(agent, station, through)
            .unwrap_or_else(|error| panic!("{} daily archive: {error}", place.city));
        assert!(days.contains_key(&through), "{} daily report", place.city);
        let observation = nws::fetch(agent, station)
            .unwrap_or_else(|error| panic!("{} observation: {error}", place.city));
        assert!(
            observation.reported_at <= Utc::now(),
            "{} observation time",
            place.city
        );
    }
}

#[test]
#[ignore = "uses the public RCC ACIS, NWS and Iowa State IEM services"]
fn live_fallback_feeds() {
    let weather = WeatherData::new();
    let agent = weather.agent.as_ref().unwrap();
    let now = Utc::now();
    for place in catalog::PLACES {
        let station = &place.station;
        let today = place.local_day(now);
        let reports = acis::fetch(agent, station, today)
            .unwrap_or_else(|error| panic!("{} ACIS: {error}", place.city));
        assert!(
            reports
                .keys()
                .next_back()
                .is_some_and(|date| today - *date < chrono::TimeDelta::days(7)),
            "{} recent station observations",
            place.city
        );
        let forecast = forecast::fetch(agent, station, place.time_zone())
            .unwrap_or_else(|error| panic!("{} forecast: {error}", place.city));
        assert!(
            forecast
                .reading(today + chrono::TimeDelta::days(1))
                .is_some(),
            "{} upcoming forecast",
            place.city
        );
        let historical = archived_forecast::fetch(
            agent,
            station,
            NaiveDate::from_ymd_opt(2026, 7, 15).unwrap(),
            place.time_zone(),
        )
        .unwrap_or_else(|error| panic!("{} IEM: {error}", place.city))
        .unwrap();
        assert!(
            historical.high_c.is_some() && historical.morning_low_c.is_some(),
            "{} archived forecast",
            place.city
        );
    }
}
