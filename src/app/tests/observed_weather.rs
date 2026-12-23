//! Exercises the real-data dashboard with NOAA/NWS response fixtures, without HTTP.

use super::harness::UiTest;
use crate::{archive::BaselinePeriod, catalog, weather_data::DailySource};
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
    let mut ui = UiTest::new(width, 1600.0);
    let station = &catalog::search("Seattle")[0].station;
    let yesterday = NaiveDate::from_ymd_opt(2026, 8, 15).unwrap();
    ui.app
        .weather
        .load_fixture(station, DAILY, LATEST, yesterday);
    ui.click("Seattle");
    ui
}

fn range_bars(ui: &UiTest, heading: &str) -> Vec<eframe::egui::Mesh> {
    let card = ui.background_at(ui.find(heading).unwrap()).rect;
    let bars: Vec<_> = ui
        .output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            eframe::egui::Shape::Mesh(mesh)
                if {
                    let bounds = mesh.calc_bounds();
                    card.contains_rect(bounds) && (bounds.height() - 5.0).abs() < 0.1
                } =>
            {
                Some(mesh.as_ref().clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(bars.len(), 3);
    bars
}

#[test]
fn the_comparison_period_updates_the_day_ranges_without_changing_chart_lines() {
    let mut ui = UiTest::new(1280.0, 1600.0);
    let station = &catalog::search("Seattle")[0].station;
    ui.app.weather.load_fixture(
        station,
        "STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES,PRCP,PRCP_ATTRIBUTES\n\
         USW00024233,1975-08-16,10,,0,,,\n\
         USW00024233,1985-08-16,14,,4,,,\n\
         USW00024233,2010-08-16,20,,8,,,\n\
         USW00024233,2015-08-16,24,,14,,,\n\
         USW00024233,2025-08-16,26,,17,,,\n",
        LATEST,
        NaiveDate::from_ymd_opt(2026, 8, 15).unwrap(),
    );
    ui.click("Seattle");
    ui.choose_year(2025);
    ui.click("°C");
    ui.click("1991–2020 averages");

    let day_contains = |ui: &UiTest, labels: &[&str]| {
        let day = ui
            .background_at(ui.find("This day vs average").unwrap())
            .rect;
        for label in labels {
            assert!(
                ui.text_positions(label).any(|at| day.contains(at)),
                "day card: {label}"
            );
        }
    };
    day_contains(
        &ui,
        &[
            "Avg. 22°C",
            "Avg. 11°C",
            "4°C warmer",
            "6°C warmer",
            "−1 SD: 20°C",
        ],
    );
    ui.click("1961–1990");
    day_contains(
        &ui,
        &[
            "Avg. 12°C",
            "Avg. 2°C",
            "14°C warmer",
            "15°C warmer",
            "−1 SD: 10°C",
            "26°C (2025)",
            "10°C (1975)",
        ],
    );
    assert!(ui.find("1991–2020 average").is_some());
    assert!(ui.find("1961–1990 average").is_none());

    ui.choose_year(2015);
    assert_eq!(ui.app.comparison_period, BaselinePeriod::WmoReference);
    day_contains(&ui, &["12°C warmer"]);
    ui.click("1991–2020");
    day_contains(&ui, &["2°C warmer"]);
}

#[test]
fn the_plot_hover_previews_temperatures_without_a_precipitation_tooltip() {
    let mut ui = open_seattle();
    let oldest_high = ui
        .circles(2.0)
        .into_iter()
        .filter(|marker| marker.fill == crate::theme::Palette::LIGHT.hot)
        .min_by(|a, b| a.center.x.total_cmp(&b.center.x))
        .expect("a high marker for the oldest observation");
    ui.hover(oldest_high.center + eframe::egui::vec2(1.0, 0.0));
    // Let the tooltip delay elapse in the headless clock.
    for _ in 0..45 {
        ui.frame(vec![], eframe::egui::Modifiers::NONE);
    }
    assert!(ui
        .find("Preview year: 1998  ·  High 66°F  ·  Midpoint 59°F  ·  Low 52°F")
        .is_some());
    assert!(ui.find("Precipitation: 0.15 in").is_none());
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
    assert_eq!(tracks, 3);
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
    assert!(ui.find("August 16th, 2025").is_some());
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
    let forecast_high = |ui: &UiTest| {
        let history = ui
            .background_at(ui.find("Temperature history").unwrap())
            .rect;
        ui.output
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
                    history.contains(center).then_some(center)
                }
                _ => None,
            })
            .expect("a forecast high diamond on the plot")
    };
    ui.hover(forecast_high(&ui));
    assert!(ui
        .find("Selected year: 2026*  ·  High 77°F  ·  Midpoint 68°F  ·  Overnight low 59°F")
        .is_some());
    assert!(ui.find("Latest observation").is_some());
    assert!(ui
        .find("August 16 · 3 archive instances · 1 forecast")
        .is_some());

    ui.choose_year(2025);
    let current = forecast_high(&ui);
    ui.hover(current);
    assert!(ui
        .find("Preview year: 2026*  ·  High 77°F  ·  Midpoint 68°F  ·  Overnight low 59°F")
        .is_some());
    ui.click_at(current);
    assert_eq!(ui.selected().date(), today);

    ui.choose_day(17);
    assert!(ui.find("August 17th, 2026").is_some());
    assert!(ui.find("This day vs average").is_some());
    assert!(ui.find("75°F*").is_some());
    assert!(ui.find("OVERNIGHT LOW").is_some());
    assert!(ui.find("—").is_some());
    assert!(ui
        .find("Selected year: 2026*  ·  High 75°F  ·  Midpoint —  ·  Overnight low —")
        .is_some());
    assert!(ui.find("Latest observation").is_none());

    ui.choose_day(15);
    assert!(ui.find("August 15th, 2026").is_some());
    assert!(ui.find("RCC ACIS / NOAA NOWData").is_some());
    assert!(ui.find("80°F*").is_some());
    assert!(ui.find("* NWS forecast").is_none());
    assert!(ui.find("August 15 · 1 archive instances").is_some());
    assert!(ui.find("Preliminary RCC ACIS observation").is_some());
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
    assert!(ui
        .find("Selected year: 2026*  ·  High 70°F  ·  Midpoint 62°F  ·  Morning low 54°F")
        .is_some());
    assert!(ui.find("Archived forecast (GFS MOS)").is_some());
    assert!(ui
        .find("August 14 · 0 archive instances · 1 forecast")
        .is_some());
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
    let before = range_bars(&ui, "This day vs average");
    ui.click("Automatic");
    ui.click("RCC ACIS (preliminary)");
    assert_eq!(
        range_bars(&ui, "This day vs average"),
        before,
        "the source should move the reading markers, not the range bars or bands"
    );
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
    assert!(ui
        .find("Selected year: 2025  ·  High 74°F  ·  Midpoint 66°F  ·  Low 59°F")
        .is_some());
    ui.choose_year(2016);
    assert_eq!(ui.app.daily_source, DailySource::Automatic);
    assert_eq!(ui.selected().today(), today);
}

#[test]
fn arriving_forecasts_do_not_move_or_resize_the_observed_ranges() {
    for width in [1280.0, 1000.0, 440.0] {
        let mut ui = open_seattle_at_width(width);
        let before = range_bars(&ui, "Today vs average");
        let place = ui.selected().place();
        let today = ui.selected().today();
        ui.app
            .weather
            .load_recent_fixture(place, RECENT, FORECAST, today);
        ui.frame(vec![], eframe::egui::Modifiers::NONE);
        assert!(ui.find("77°F*").is_some());
        assert_eq!(
            range_bars(&ui, "Today vs average"),
            before,
            "range geometry at {width} px"
        );
    }
}

#[test]
fn saranac_lake_labels_area_and_airport_observations_in_the_same_history() {
    let mut ui = UiTest::new(1280.0, 1600.0);
    let station = &catalog::search("Saranac Lake")[0].station;
    ui.app.weather.load_fixture(
        station,
        "STATION,DATE,TMAX,TMAX_ATTRIBUTES,TMIN,TMIN_ATTRIBUTES,PRCP,PRCP_ATTRIBUTES\n\
         USW00094740,1998-08-16,24,,12,,,\n\
         USW00094740,2025-08-16,22,,10,,,\n",
        LATEST,
        NaiveDate::from_ymd_opt(2026, 8, 15).unwrap(),
    );
    ui.app.weather.load_area_fixture(
        station,
        r#"{"meta":{"sids":["SLKthr 9"]},"data":[
        ["1965-08-16",["80"," ","USC00306459"],["60"," ","USC00306459"],["0.03"," ","USC00306459"]],
        ["1975-08-16",["70"," ","USC00303102"],["52"," ","USC00303102"],["0.00"," ","USC00303102"]],
        ["1995-08-16",["68"," ","USC00306957"],["50"," ","USC00306957"],["0.00"," ","USC00306957"]]
    ]}"#,
    );

    ui.click("Saranac Lake");
    ui.choose_year(1965);
    assert!(ui.find("August 16th, 1965").is_some());
    assert!(ui.find("· Paul Smiths").is_some());
    assert!(ui
        .find("Saranac Lake Area observation (ThreadEx)")
        .is_some());
    assert!(ui.find("August 16 · 5 archive instances").is_some());
    ui.click("1961–1990 averages");
    assert!(ui.find("1961–1990 average").is_some());

    ui.choose_year(2025);
    assert!(ui
        .find("· Adirondack Regional Airport (USW00094740)")
        .is_some());
    assert!(ui.find("Airport · NOAA/NCEI observation").is_some());
    assert!(ui.find("· Paul Smiths").is_none());
}
