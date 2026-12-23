use super::*;

fn saranac() -> &'static Station {
    catalog::search("Saranac Lake", DataMode::Real)[0]
        .station()
        .unwrap()
}

const AREA: &str = r#"{"meta":{"sids":["SLKthr 9"]},"data":[
    ["1964-12-31",["80"," ","USC00306459"],["60"," ","USC00306459"],["0.10"," ","USC00306459"]],
    ["1965-01-01",["32"," ","USC00306459"],["14"," ","USC00306459"],["T"," ","USC00306459"]],
    ["1965-01-02",["32","M","USC00306459"],["14"," ","USC00303102"],["0.00"," ","USC00306459"]],
    ["1965-01-03",["M","M",""],["M","M",""],["M","M",""]],
    ["1998-06-05",["68"," ","USC00306957"],["50"," ","306957"],["1.00","A","306957"]],
    ["1998-06-06",["86"," ","USW00094740"],["59"," ","USW00094740"],["0.20"," ","USW00094740"]]
]}"#;

#[test]
fn the_area_parser_keeps_usable_pairs_and_sites_only_before_the_airport_era() {
    let series = saranac().threadex.unwrap();
    let data = acis::parse_area(AREA.as_bytes(), series).unwrap();
    let first = &data[&crate::archive::FIRST_DATE];
    assert_eq!(
        first.weather,
        Weather {
            high_c: 0.0,
            low_c: -10.0,
            precip_mm: Some(0.0)
        }
    );
    assert_eq!(
        first.temperature_sites().collect::<Vec<_>>(),
        ["Paul Smiths"]
    );
    let last = &data[&series.station_start.pred_opt().unwrap()];
    assert_eq!(last.temperature_sites().collect::<Vec<_>>(), ["Ray Brook"]);
    assert_eq!(last.weather.precip_mm, None);
    assert_eq!(data.len(), 2);
    assert!(
        acis::parse_area(AREA.replace("SLKthr 9", "USW00094740 6").as_bytes(), series).is_err()
    );
}

#[test]
fn airport_reports_take_over_on_the_cutover_and_do_not_fill_area_gaps() {
    let station = saranac();
    let cutover = station.archive_start();
    let days = noaa::parse(
        "STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES,PRCP,PRCP_ATTRIBUTES\n\
         USW00094740,1965-01-02,26,,15,,,\n\
         USW00094740,1998-06-05,25,,15,,,\n\
         USW00094740,1998-06-06,24,,14,,,\n"
            .as_bytes(),
        station,
        date(2026, 15),
    )
    .unwrap();
    let mut weather = WeatherData::offline();
    weather
        .stations
        .entry(station.city_id)
        .or_default()
        .archive
        .value = Some(days);
    weather.load_area_fixture(station, AREA);
    let view = weather.station_weather(station, date(2026, 16));
    for (date, source, high) in [
        (crate::archive::FIRST_DATE, DailySource::ThreadEx, 0.0),
        (cutover.pred_opt().unwrap(), DailySource::ThreadEx, 20.0),
        (cutover, DailySource::Noaa, 24.0),
    ] {
        let readings = view
            .readings(date)
            .map(|(source, _)| source)
            .collect::<Vec<_>>();
        assert_eq!(readings, [source]);
        let reading = view.choose(date, DailySource::Automatic).unwrap();
        assert_eq!(reading.observation().unwrap().high_c, high);
    }
    assert!(view
        .choose(
            crate::archive::FIRST_DATE.succ_opt().unwrap(),
            DailySource::Automatic
        )
        .is_none());
}

#[test]
#[ignore = "uses the public RCC ACIS ThreadEx service"]
fn live_saranac_lake_area() {
    let weather = WeatherData::new();
    let series = saranac().threadex.unwrap();
    let data = acis::fetch_area(weather.agent.as_ref().unwrap(), series).unwrap();
    let old = &data[&NaiveDate::from_ymd_opt(1965, 7, 15).unwrap()];
    assert!(old.temperature_sites().any(|site| site == "Paul Smiths"));
    assert!(data.keys().all(|&date| date < series.station_start));
}
