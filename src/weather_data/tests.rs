use super::*;
use crate::{
    archive::{DataMode, Weather},
    catalog,
};
use chrono::TimeZone;

fn date(year: i32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, 8, day).unwrap()
}

fn seattle() -> &'static Station {
    catalog::search("Seattle", DataMode::Real)[0]
        .station()
        .unwrap()
}

#[test]
fn parses_metric_daily_summaries_without_inventing_missing_measurements() {
    let csv = r#""STATION","DATE","PRCP","PRCP_ATTRIBUTES","TMAX","TMAX_ATTRIBUTES","TMIN","TMIN_ATTRIBUTES"
"USW00024233","2025-08-15","19.3",",,W,2400","20.0",",,W","16.1",",,W"
"USW00024233","2025-08-16","","","23.3",",,W","15.0",",,W"
"USW00024233","2025-08-17","0.0","T,,W,2400","23.3",",,W","15.6",",,W"
"USW00024233","2025-08-18","0.0",",,W,2400","22.0",",X,W","16.0",",,W"
"USW00024233","2025-08-19","0.0","P,,W,2400","23.3",",,W","15.6",",,W"
"USW00024233","2025-08-20","0.0",",,W,2400","22.0",",,W","",""
"USW00024233","2025-08-21","0.0",",,W,2400","22.0",",,W","16.0",",,W"
"#;
    let days = noaa::parse(csv.as_bytes(), seattle(), date(2025, 20)).unwrap();
    assert_eq!(days.len(), 4);
    assert_eq!(
        days[&date(2025, 15)],
        Weather {
            high_c: 20.0,
            low_c: 16.1,
            precip_mm: Some(19.3)
        }
    );
    assert_eq!(days[&date(2025, 16)].precip_mm, None);
    assert_eq!(days[&date(2025, 17)].precip_mm, Some(0.0));
    assert_eq!(days[&date(2025, 19)].precip_mm, None);
    for day in [18, 20, 21] {
        assert!(!days.contains_key(&date(2025, day)));
    }
    let another_station = catalog::search("Miami", DataMode::Real)[0]
        .station()
        .unwrap();
    assert!(noaa::parse(csv.as_bytes(), another_station, date(2025, 20)).is_err());
}

#[test]
fn rejects_an_http_success_body_that_is_not_the_daily_csv() {
    let html = "<html>Service temporarily unavailable</html>";
    assert!(noaa::parse(html.as_bytes(), seattle(), date(2025, 16)).is_err());
}

#[test]
fn only_a_timestamped_nws_temperature_in_celsius_counts_as_an_observation() {
    let json = r#"{"properties":{"timestamp":"2026-08-16T18:35:00-07:00","temperature":{"unitCode":"wmoUnit:degC","value":16.1}}}"#;
    let observation = nws::parse(json.as_bytes()).unwrap();
    assert_eq!(
        observation.reported_at,
        Utc.with_ymd_and_hms(2026, 8, 17, 1, 35, 0).unwrap()
    );
    assert_eq!(observation.temperature_c, 16.1);
    for malformed in [
        json.replace("16.1", "null"),
        json.replace("degC", "degF"),
        json.replace("18:35:00-07:00", "bad"),
    ] {
        assert!(nws::parse(malformed.as_bytes()).is_err());
    }
}

#[test]
fn a_failed_refresh_keeps_the_last_value_and_waits_before_retrying() {
    let (sender, receiver) = mpsc::channel();
    sender.send(None).unwrap();
    let mut feed = Feed {
        value: Some(42),
        pending: Some(receiver),
        ..Feed::default()
    };
    let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
    feed.refresh(
        now,
        OBSERVATION_REFRESH,
        || {},
        || unreachable!("should not retry immediately"),
    );
    assert!(matches!(
        feed.status(),
        Status::Ready {
            value: 42,
            refresh_failed: true
        }
    ));
    assert_eq!(feed.next_request, Some(now + RETRY_DELAY));
    assert!(feed.pending.is_none());
}

/// Opt in with `cargo test --locked live_endpoints -- --ignored`.
#[test]
#[ignore = "uses the public NOAA and NWS services"]
fn live_endpoints() {
    let weather = WeatherData::new();
    let agent = weather.agent.as_ref().unwrap();
    let through = date(2025, 16);
    for place in catalog::cities(DataMode::Real) {
        let station = place.station().unwrap();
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
