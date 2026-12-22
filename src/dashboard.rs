//! The city page, assembled from the panels in `dashboard/`.

mod date_bar;
mod day_reading;
mod temperature_chart;

use crate::{
    app::Action,
    archive::{DataMode, Units, BASELINE_YEARS, FIRST_YEAR},
    catalog::Place,
    layout,
    map::Atlas,
    selection::{ArchiveDay, Selection},
    theme,
};
use chrono::NaiveDate;
use eframe::egui::{Align, FontSelection, Layout, TextWrapMode, Ui, WidgetText};

/// From this width the page splits into a main column and a side column holding the map.
const TWO_COLUMNS_MIN_WIDTH: f32 = 892.0;
/// Keep the side map proportionate to the compact two-row day card.
const SIDE_MAP_HEIGHT: f32 = 166.0;
const STACKED_MAP_HEIGHT: f32 = 230.0;
/// From this width the date sits beside the city name instead of below it.
const DATE_BESIDE_TITLE_MIN_WIDTH: f32 = 680.0;
/// From this width the city name is set in a larger size.
const LARGE_TITLE_MIN_WIDTH: f32 = 650.0;
const LEAP_DAY_NOTE: &str = "Only leap years have a February 29 instance.";

pub(crate) fn show(
    ui: &mut Ui,
    selection: &Selection,
    units: Units,
    atlas: &mut Atlas,
    mode: DataMode,
) -> Option<Action> {
    let place = selection.place();
    let open_city = |picked: Option<&'static Place>| {
        // Clicking the pin of the city already open does nothing.
        picked
            .filter(|other| other.id != place.id)
            .map(Action::OpenPlace)
    };
    title(ui, selection);
    ui.add_space(4.0);

    let Some(day) = selection.archive_day() else {
        // The map and city remain useful even when there are no readings to chart.
        return open_city(atlas.card(ui, Some(place), STACKED_MAP_HEIGHT, mode));
    };
    let date_control = date_bar::show(ui, &day);
    ui.add_space(10.0);
    let map_pick = day_and_map(ui, place, &day, units, atlas, mode);

    ui.add_space(14.0);
    let jump_to_chart = matches!(date_control, Some(date_bar::Choice::ShowHistory));
    let chart_action = temperature_chart::show(ui, &day, units, jump_to_chart);

    let date_pick = match date_control {
        Some(date_bar::Choice::OpenDate(date)) => Some(date),
        _ => None,
    };
    date_pick
        .map(Action::OpenDate)
        .or(chart_action)
        .or_else(|| open_city(map_pick))
}

/// The selected day's reading and map, side by side or stacked on narrow screens.
fn day_and_map(
    ui: &mut Ui,
    place: &Place,
    day: &ArchiveDay<'_>,
    units: Units,
    atlas: &mut Atlas,
    mode: DataMode,
) -> Option<&'static Place> {
    if ui.available_width() >= TWO_COLUMNS_MIN_WIDTH {
        layout::columns(ui, &[0.623, 0.377], 14.0, |columns| {
            day_reading::show(&mut columns[0], day, units);
            location_panel(&mut columns[1], atlas, place, SIDE_MAP_HEIGHT, mode)
        })
    } else {
        day_reading::show(ui, day, units);
        ui.add_space(12.0);
        location_panel(ui, atlas, place, STACKED_MAP_HEIGHT, mode)
    }
}

fn location_panel(
    ui: &mut Ui,
    atlas: &mut Atlas,
    place: &Place,
    map_height: f32,
    mode: DataMode,
) -> Option<&'static Place> {
    let picked = atlas.card(ui, Some(place), map_height, mode);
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
                date_heading(ui, selection.date())
            });
        });
    } else {
        place_heading(ui, selection.place(), width);
        date_heading(ui, selection.date());
    }
}

fn place_heading(ui: &mut Ui, place: &Place, page_width: f32) {
    const AREA_GAP: f32 = 14.0;
    let colors = theme::colors(ui);
    let size = if page_width > LARGE_TITLE_MIN_WIDTH {
        43.0
    } else {
        38.0
    };
    let city = theme::text(place.city, theme::display(size), colors.ink);
    let area = theme::kicker(place.area().to_uppercase(), colors.green);
    let text_width = |text| {
        WidgetText::from(text)
            .into_galley(
                ui,
                Some(TextWrapMode::Extend),
                f32::INFINITY,
                FontSelection::Default,
            )
            .size()
            .x
    };
    if text_width(city.clone()) + AREA_GAP + text_width(area.clone()) <= ui.available_width() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = AREA_GAP;
            ui.label(city);
            ui.label(area);
        });
    } else {
        ui.label(city);
        ui.label(area);
    }
}

fn date_heading(ui: &mut Ui, date: NaiveDate) {
    ui.label(theme::text(
        date.format("%B %-d, %Y").to_string(),
        theme::display(24.0),
        theme::colors(ui).ink,
    ));
}

fn open_date_hint(date: NaiveDate) -> String {
    format!("Open {}", date.format("%B %-d, %Y"))
}

fn method_note(ui: &mut Ui) {
    ui.label(theme::text(
        format!(
            "Demo archive starts in {FIRST_YEAR}. Averages use simulated instances from {}–{}. \
             A single day’s difference from average isn’t evidence of climate change.",
            BASELINE_YEARS.start(),
            BASELINE_YEARS.end()
        ),
        theme::sans(11.5),
        theme::colors(ui).muted,
    ));
}
