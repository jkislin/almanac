//! Exercises the real-data dashboard with NOAA/NWS response fixtures, without HTTP.

use super::harness::UiTest;
use crate::{archive::DataMode, catalog};
use chrono::{NaiveDate, TimeDelta, TimeZone, Utc};

const DAILY: &str = "STATION,DATE,PRCP,PRCP_ATTRIBUTES,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES\n\
USW00024233,1998-08-16,3.8,\",,W,2400\",19.0,\",,W\",11.0,\",,W\"\n\
USW00024233,2016-08-16,,,22.0,\",,W\",14.0,\",,W\"\n\
USW00024233,2025-08-16,0.0,\"T,,W,2400\",23.3,\",,W\",15.0,\",,W\"\n";
const LATEST: &str = r#"{"properties":{"timestamp":"2026-08-17T01:35:00+00:00","temperature":{"unitCode":"wmoUnit:degC","value":16.1}}}"#;
const RECENT: &str = r#"{"meta":{"sids":["USW00024233 6"]},"data":[
    ["2026-08-15",["80"," "],["60"," "],["T"," "]]]}"#;
const FORECAST: &str = r#"{"properties":{"updateTime":"2026-08-16T19:00:00Z",
    "maxTemperature":{"uom":"wmoUnit:degF","values":[
        {"validTime":"2026-08-16T13:00:00-07:00/PT6H","value":77},
        {"validTime":"2026-08-17T07:00:00-07:00/PT12H","value":75}]},
    "minTemperature":{"uom":"wmoUnit:degF","values":[
        {"validTime":"2026-08-16T19:00:00-07:00/PT13H","value":59}]}}}"#;
const GFS_MOS: &str = r#"{"data":[
    {"station":"KSEA","model":"GFS","runtime_utc":"2026-08-13T12:00:00.000","ftime_utc":"2026-08-14T12:00:00.000","n_x":54},
    {"station":"KSEA","model":"GFS","runtime_utc":"2026-08-13T12:00:00.000","ftime_utc":"2026-08-15T00:00:00.000","n_x":70}] }"#;

fn open_seattle() -> UiTest {
    open_seattle_at_width(1280.0)
}

fn open_seattle_at_width(width: f32) -> UiTest {
    let mut ui = UiTest::new(width, 1200.0);
    let station = catalog::search("Seattle", DataMode::Real)[0]
        .station()
        .unwrap();
    let yesterday = NaiveDate::from_ymd_opt(2026, 8, 15).unwrap();
    ui.app
        .weather
        .load_fixture(station, DAILY, LATEST, yesterday);
    ui.click("Seattle");
    ui
}

#[test]
fn the_latest_observation_is_inside_the_day_card_and_matches_the_map() {
    for width in [1280.0, 1000.0, 440.0] {
        let mut ui = open_seattle_at_width(width);
        let place = ui.selected().place();
        let today = ui.selected().today();
        let overlap = r#"{"meta":{"sids":["USW00024233 6"]},"data":[["2025-08-16",["91"," "],["70"," "],["0.12"," "]]]}"#;
        ui.app
            .weather
            .load_recent_fixture(place, overlap, FORECAST, today);
        ui.frame(vec![], eframe::egui::Modifiers::NONE);
        let day = ui.background_at(ui.find("Today vs average").unwrap()).rect;
        let latest = ui.find("Latest observation").unwrap();
        let map = ui
            .background_at(ui.find("47.61° N  ·  122.33° W").unwrap())
            .rect;
        assert!(day.contains(latest));
        assert!(latest.y > ui.find("59°F*").unwrap().y);
        if width >= 1000.0 {
            assert!(
                (day.height() - map.height()).abs() <= 1.0,
                "{width}: day={day:?}, map={map:?}"
            );
            assert!((day.top() - map.top()).abs() <= 1.0);
        } else {
            assert!((day.width() - map.width()).abs() <= 1.0);
            assert!(day.bottom() < map.top());
        }
    }
}

#[test]
fn shows_the_live_station_temperature_separately_from_cited_daily_history() {
    let mut ui = open_seattle();
    assert!(ui.find("Latest observation").is_some());
    assert!(ui.find("61°F").is_some());
    assert!(ui.find("Observed Aug 16, 6:35 PM PDT").is_some());
    assert!(ui.find("NWS station observations").is_some());
    assert!(ui
        .find("· Seattle–Tacoma International Airport (KSEA)")
        .is_some());
    assert!(ui.find("Today vs average").is_some());
    let comparison = ui.background_at(ui.find("Today vs average").unwrap()).rect;
    // The historical tracks and baseline do not need a forecast response to paint.
    let tracks = ui
        .output
        .shapes
        .iter()
        .filter(|clipped| match &clipped.shape {
            eframe::egui::Shape::Mesh(mesh) => {
                let bounds = mesh.calc_bounds();
                comparison.contains_rect(bounds) && (bounds.height() - 5.0).abs() < 0.1
            }
            _ => false,
        })
        .count();
    assert_eq!(tracks, 2);
    assert!(ui.find("1991–2020 baseline").is_some());
    assert!(
        ui.find("The NWS forecast is unavailable.").is_some()
            || ui.find("Loading the NWS forecast…").is_some()
    );
    assert!(ui.find("August 16 · 3 archive instances").is_some());
    assert!(ui
        .find("· Seattle–Tacoma International Airport (USW00024233)")
        .is_some());

    ui.choose_year(2025);
    assert!(ui.find("August 16, 2025").is_some());
    assert!(ui.find("This day vs average").is_some());
    assert!(ui.find("Latest observation").is_none());
    assert!(ui.find("74°F").is_some());
    assert!(ui.find("NOAA/NCEI GHCN-Daily").is_some());
    assert!(ui
        .find("· Seattle–Tacoma International Airport (USW00024233)")
        .is_some());

    ui.click("Today");
    ui.now += TimeDelta::hours(3);
    ui.frame(vec![], eframe::egui::Modifiers::NONE);
    assert!(ui
        .find("This observation is more than two hours old.")
        .is_some());
}

#[test]
fn switching_cities_does_not_show_the_previous_stations_measurements() {
    let mut ui = open_seattle();
    ui.search_for("Miami");
    ui.key(eframe::egui::Key::Enter, eframe::egui::Modifiers::NONE);
    assert!(ui.find("Unavailable").is_some());
    assert!(ui
        .find("The latest station temperature is unavailable.")
        .is_some());
    assert!(ui.find("61°F").is_none());
    assert!(ui
        .find("· Seattle–Tacoma International Airport (KSEA)")
        .is_none());
}

#[test]
fn today_upcoming_and_recent_days_show_the_right_kind_of_temperature() {
    let mut ui = open_seattle();
    let seattle = ui.selected().place();
    let today = ui.selected().today();
    ui.app
        .weather
        .load_recent_fixture(seattle, RECENT, FORECAST, today);
    ui.frame(vec![], eframe::egui::Modifiers::NONE);

    let comparison = ui.background_at(ui.find("Today vs average").unwrap()).rect;
    assert!(comparison.contains(ui.find("77°F*").unwrap()));
    assert!(comparison.contains(ui.find("59°F*").unwrap()));
    assert!(ui.find("* NWS forecast").is_some());
    let history = ui
        .background_at(ui.find("Temperature history").unwrap())
        .rect;
    assert!(history.contains(ui.find("Forecast*").unwrap()));
    let table = ui
        .background_at(ui.find("Compare years for Aug 16").unwrap())
        .rect;
    assert!(ui.text_positions("2026*").any(|at| table.contains(at)));
    assert!(ui.text_positions("77°F").any(|at| table.contains(at)));
    assert!(ui.text_positions("59°F").any(|at| table.contains(at)));
    assert!(table.contains(ui.find("Forecast").unwrap()));
    // The forecast is a real point on the plot, not just a note beside the table.
    let high = ui
        .output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            eframe::egui::Shape::Path(path)
                if path.closed
                    && path.points.len() == 4
                    && path.stroke.color
                        == eframe::egui::epaint::ColorMode::Solid(
                            crate::theme::Palette::LIGHT.hot,
                        ) =>
            {
                let center = path.visual_bounding_rect().center();
                (history.contains(center) && !table.contains(center)).then_some(center)
            }
            _ => None,
        })
        .unwrap();
    ui.hover(high);
    assert!(ui
        .find("Selected year: 2026*  ·  High 77°F  ·  Overnight low 59°F")
        .is_some());
    assert!(ui.find("Latest observation").is_some());
    assert!(ui
        .find("August 16 · 3 archive instances · 1 forecast")
        .is_some());

    ui.choose_year(2025);
    let table = ui
        .background_at(ui.find("Compare years for Aug 16").unwrap())
        .rect;
    let current = ui
        .text_positions("2026*")
        .find(|at| table.contains(*at))
        .unwrap();
    ui.click_at(current);
    assert_eq!(ui.selected().date(), today);

    ui.choose_year(2016);
    let table = ui
        .background_at(ui.find("Compare years for Aug 16").unwrap())
        .rect;
    ui.scroll_at(table.center(), 800.0);
    assert!(ui.text_positions("2026*").any(|at| table.contains(at)));
    ui.click("Today");

    ui.choose_day(17);
    assert!(ui.find("August 17, 2026").is_some());
    assert!(ui.find("This day vs average").is_some());
    assert!(ui.find("75°F*").is_some());
    assert!(ui.find("OVERNIGHT LOW").is_some());
    assert!(ui.find("—").is_some());
    assert!(ui.find("Latest observation").is_none());

    ui.choose_day(15);
    assert!(ui.find("August 15, 2026").is_some());
    assert!(ui.find("RCC ACIS / NOAA NOWData").is_some());
    assert!(ui.find("80°F*").is_some());
    assert!(ui.find("* NWS forecast").is_none());
    assert!(ui.find("August 15 · 1 archive instances").is_some());
    assert!(ui.find("2026*").is_some());
}

#[test]
fn a_past_gap_can_show_an_archived_forecast_without_creating_an_archive_instance() {
    let mut ui = open_seattle();
    let seattle = ui.selected().place();
    let date = NaiveDate::from_ymd_opt(2026, 8, 14).unwrap();
    let run = Utc.with_ymd_and_hms(2026, 8, 13, 12, 0, 0).unwrap();
    ui.app
        .weather
        .load_archived_forecast_fixture(seattle, date, run, GFS_MOS);
    ui.choose_day(14);
    assert_eq!(ui.selected().date(), date);
    assert!(ui.find("This day vs average").is_some());
    assert!(ui.find("70°F*").is_some());
    assert!(ui.find("54°F*").is_some());
    assert!(ui.find("MORNING LOW").is_some());
    assert!(ui
        .find("* Archived forecast (GFS MOS via Iowa State IEM)")
        .is_some());
    let table = ui
        .background_at(ui.find("Compare years for Aug 14").unwrap())
        .rect;
    assert!(ui.text_positions("2026*").any(|at| table.contains(at)));
    assert!(table.contains(ui.find("Archived forecast").unwrap()));
    assert!(ui
        .find("August 14 · 0 archive instances · 1 forecast")
        .is_some());
    assert!(ui
        .selected()
        .observed_history(crate::weather_data::DailyReports {
            noaa: ui.app.weather.archive(seattle.station().unwrap()).value(),
            acis: ui.app.weather.recent(seattle.station().unwrap()).value(),
        })
        .is_none());
}

#[test]
fn automatic_prefers_noaa_but_the_source_picker_can_show_the_acis_report() {
    let mut ui = open_seattle();
    let seattle = ui.selected().place();
    let today = ui.selected().today();
    let overlap = r#"{"meta":{"sids":["USW00024233 6"]},"data":[["2025-08-16",["91"," "],["70"," "],["0.12"," "]]]}"#;
    let today_after_overlap = NaiveDate::from_ymd_opt(2025, 8, 17).unwrap();
    ui.app
        .weather
        .load_recent_fixture(seattle, overlap, FORECAST, today_after_overlap);
    ui.choose_year(2025);
    assert!(ui.find("74°F").is_some());
    assert!(ui.find("Daily temperatures source").is_some());
    ui.click("Automatic");
    ui.click("RCC ACIS (preliminary)");
    let comparison = ui
        .background_at(ui.find("This day vs average").unwrap())
        .rect;
    assert!(comparison.contains(ui.find("91°F*").unwrap()));
    assert!(ui
        .find("* Preliminary station observation; may be revised.")
        .is_some());
    assert!(ui
        .find("August 16 · 3 archive instances · 1 forecast")
        .is_some());
    assert_eq!(ui.selected().today(), today);
}
