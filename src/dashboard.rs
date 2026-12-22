//! The city page, assembled from the panels in `dashboard/`.

mod comparison;
mod date_bar;
mod day_reading;
mod record_book;
mod temperature_chart;

use crate::{
    app::Action,
    archive::{Units, BASELINE_YEARS, FIRST_YEAR},
    catalog::Place,
    icons::Icon,
    layout,
    map::Atlas,
    selection::Selection,
    theme,
};
use chrono::NaiveDate;
use eframe::egui::{vec2, Align, Layout, Ui};

/// From this width the page splits into a main column and a side column holding the map.
const TWO_COLUMNS_MIN_WIDTH: f32 = 892.0;
const SIDE_MAP_HEIGHT: f32 = 214.0;
const STACKED_MAP_HEIGHT: f32 = 230.0;
/// From this width the date sits beside the city name instead of below it.
const DATE_BESIDE_TITLE_MIN_WIDTH: f32 = 680.0;
/// From this width the city name is set in a larger size.
const LARGE_TITLE_MIN_WIDTH: f32 = 650.0;
const LEAP_DAY_NOTE: &str = "Only leap years have a February 29 edition.";

pub(crate) fn show(
    ui: &mut Ui,
    selection: &Selection,
    units: Units,
    atlas: &mut Atlas,
) -> Option<Action> {
    title(ui, selection);
    ui.add_space(4.0);
    let date_control = date_bar::show(ui, selection);
    ui.add_space(10.0);
    let (comparison_pick, map_pick) = details(ui, selection, units, atlas);

    ui.add_space(14.0);
    let record_pick = record_book::show(ui, selection, units);
    ui.add_space(12.0);
    let jump_to_chart = matches!(date_control, Some(date_bar::Choice::ShowHistory));
    let chart_action = temperature_chart::show(ui, selection, units, jump_to_chart);

    let date_pick = match date_control {
        Some(date_bar::Choice::OpenDate(date)) => Some(date),
        _ => None,
    };
    date_pick
        .or(record_pick)
        .or(comparison_pick)
        .map(Action::OpenDate)
        .or(chart_action)
        .or_else(|| {
            // Clicking the pin of the city already open does nothing.
            map_pick
                .filter(|other| other.id != selection.place().id)
                .map(Action::OpenPlace)
        })
}

/// The selected day's details and map, side by side or stacked on narrow screens.
fn details(
    ui: &mut Ui,
    selection: &Selection,
    units: Units,
    atlas: &mut Atlas,
) -> (Option<NaiveDate>, Option<&'static Place>) {
    if ui.available_width() >= TWO_COLUMNS_MIN_WIDTH {
        layout::columns(ui, &[0.623, 0.377], 14.0, |columns| {
            let date = edition_details(&mut columns[0], selection, units);
            let place = location_panel(&mut columns[1], atlas, selection.place(), SIDE_MAP_HEIGHT);
            (date, place)
        })
    } else {
        let date = edition_details(ui, selection, units);
        ui.add_space(12.0);
        let place = location_panel(ui, atlas, selection.place(), STACKED_MAP_HEIGHT);
        (date, place)
    }
}

fn edition_details(ui: &mut Ui, selection: &Selection, units: Units) -> Option<NaiveDate> {
    day_reading::show(ui, selection, units);
    ui.add_space(12.0);
    comparison::show(ui, selection, units)
}

fn location_panel(
    ui: &mut Ui,
    atlas: &mut Atlas,
    place: &Place,
    map_height: f32,
) -> Option<&'static Place> {
    let picked = atlas.card(ui, Some(place), map_height);
    ui.add_space(9.0);
    method_note(ui);
    picked
}

/// The city name with the selected date.
fn title(ui: &mut Ui, selection: &Selection) {
    let width = ui.available_width();
    if width >= DATE_BESIDE_TITLE_MIN_WIDTH {
        layout::columns(ui, &[0.65, 0.35], 10.0, |columns| {
            place_heading(&mut columns[0], selection.place(), width);
            columns[1].add_space(12.0);
            columns[1].with_layout(Layout::top_down(Align::Max), |ui| {
                date_heading(ui, selection)
            });
        });
    } else {
        place_heading(ui, selection.place(), width);
        date_heading(ui, selection);
    }
}

fn place_heading(ui: &mut Ui, place: &Place, page_width: f32) {
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 19.0;
        Icon::Pin.show(ui, vec2(17.0, 17.0), 17.0, colors.green);
        ui.label(theme::kicker(place.area().to_uppercase(), colors.green));
    });
    let size = if page_width > LARGE_TITLE_MIN_WIDTH {
        43.0
    } else {
        38.0
    };
    ui.label(theme::text(place.city, theme::display(size), colors.ink));
}

fn date_heading(ui: &mut Ui, selection: &Selection) {
    let colors = theme::colors(ui);
    let date = selection.date();
    ui.label(theme::text(
        date.format("%B %-d, %Y").to_string(),
        theme::display(24.0),
        colors.ink,
    ));
    ui.label(theme::text(
        if selection.is_today() {
            "Today at this location".to_owned()
        } else {
            format!("{} edition", date.format("%A"))
        },
        theme::sans(12.0),
        colors.muted,
    ));
}

fn open_date_hint(date: NaiveDate) -> String {
    format!("Open {}", date.format("%B %-d, %Y"))
}

fn method_note(ui: &mut Ui) {
    ui.label(theme::text(
        format!(
            "Demo archive starts in {FIRST_YEAR}. Averages use simulated editions from {}–{}. \
             A single day’s difference from average isn’t evidence of climate change.",
            BASELINE_YEARS.start(),
            BASELINE_YEARS.end()
        ),
        theme::sans(11.5),
        theme::colors(ui).muted,
    ));
}
