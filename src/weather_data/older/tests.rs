use super::*;
use crate::{catalog, weather_data::DailySource};

#[test]
fn the_older_download_has_three_adjacent_ten_year_blocks() {
    let ranges: Vec<_> = blocks().collect();
    assert_eq!(ranges.len(), 3);
    assert_eq!(ranges[0].start(), &OLDER_FIRST_DATE);
    assert_eq!(ranges[2].end().succ_opt(), Some(FIRST_DATE));
    for pair in ranges.windows(2) {
        assert_eq!(pair[0].end().succ_opt(), Some(*pair[1].start()));
    }
}

#[test]
fn the_older_result_is_kept_separately_for_the_requested_station() {
    let seattle = &catalog::search("Seattle")[0].station;
    let miami = &catalog::search("Miami")[0].station;
    let today = NaiveDate::from_ymd_opt(2026, 8, 17).unwrap();
    let mut weather = WeatherData::offline();
    assert_eq!(
        weather.station_weather(seattle, today).older_status(),
        OlderStatus::NotRequested
    );
    assert_eq!(
        weather.station_weather(seattle, today).first_date(),
        FIRST_DATE
    );

    let (sender, receiver) = std::sync::mpsc::channel();
    weather.older_request = Some((seattle.ghcn_id, receiver));
    assert_eq!(
        weather.station_weather(seattle, today).older_status(),
        OlderStatus::Loading
    );
    weather.request_older(miami, || panic!("another request is pending"));
    assert!(weather.station_weather(miami, today).older_download_busy());

    let archive = noaa::parse_range(
        b"STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES,PRCP,PRCP_ATTRIBUTES\nUSW00024233,1931-01-01,10,,5,,,\nUSW00024233,1961-01-01,20,,10,,,\n".as_slice(),
        seattle,
        OLDER_FIRST_DATE..=FIRST_DATE.pred_opt().unwrap(),
    ).unwrap();
    assert_eq!(archive.len(), 1);
    sender
        .send(Some(OlderArchive::Station(archive)))
        .ok()
        .unwrap();
    weather.collect_older();
    weather.request_older(seattle, || panic!("a successful result is cached"));
    let station = weather.station_weather(seattle, today);
    assert_eq!(station.older_status(), OlderStatus::Loaded);
    assert_eq!(station.first_date(), OLDER_FIRST_DATE);
    assert_eq!(
        station.observation(OLDER_FIRST_DATE).unwrap().1,
        DailySource::Noaa
    );
    assert!(station.archive().value().is_none());
    assert_eq!(
        weather.station_weather(miami, today).first_date(),
        FIRST_DATE
    );
    assert!(weather
        .station_weather(miami, today)
        .observation(OLDER_FIRST_DATE)
        .is_none());
}

#[test]
#[ignore = "uses the public NOAA and RCC ACIS services for the opt-in archive"]
fn live_older_archives() {
    let weather = WeatherData::new();
    let agent = weather.agent.as_ref().unwrap();
    let seattle = &catalog::search("Seattle")[0].station;
    let saranac = &catalog::search("Saranac Lake")[0].station;
    let day = NaiveDate::from_ymd_opt(1955, 7, 15).unwrap();
    let OlderArchive::Station(station) = fetch(agent, seattle).unwrap() else {
        panic!("Seattle uses its exact station archive");
    };
    assert!(station.contains_key(&day));
    let OlderArchive::Area(area) = fetch(agent, saranac).unwrap() else {
        panic!("Saranac Lake uses its labeled area archive");
    };
    assert!(area[&day].temperature_sites().next().is_some());
}
