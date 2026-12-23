//! The start page: city search and a world map.

use crate::{
    app::Action,
    catalog::{Place, PLACES},
    layout,
    map::Atlas,
    search::PlaceSearch,
    theme::{self, FOREST, ON_FOREST, ON_FOREST_MUTED},
};
use eframe::egui::{vec2, Frame, Margin, Ui};

/// From this width the intro card and the map sit side by side; narrower, they stack.
const SIDE_BY_SIDE_MIN_WIDTH: f32 = 890.0;
/// Side by side, the intro card stretches to about the height of the map card.
const INTRO_HEIGHT_BESIDE_MAP: f32 = 457.0;

pub(crate) fn show(
    ui: &mut Ui,
    search: &mut PlaceSearch,
    atlas: &mut Atlas,
    focus_search: bool,
) -> Option<Action> {
    let place = if ui.available_width() >= SIDE_BY_SIDE_MIN_WIDTH {
        layout::columns(ui, [0.465, 0.535], 16.0, |[intro, map]| {
            let from_search = intro_card(intro, search, focus_search, true);
            let from_map = atlas.card(map, None, 316.0);
            from_search.or(from_map)
        })
    } else {
        let from_search = intro_card(ui, search, focus_search, false);
        ui.add_space(12.0);
        let from_map = atlas.card(ui, None, 245.0);
        from_search.or(from_map)
    };

    place.map(Action::OpenPlace)
}

/// The dark card with the headline, search box and suggested cities.
fn intro_card(
    ui: &mut Ui,
    search: &mut PlaceSearch,
    focus_search: bool,
    beside_map: bool,
) -> Option<&'static Place> {
    let width = ui.available_width();
    let pad = if width > 455.0 { 28 } else { 19 };
    let frame = Frame::new()
        .fill(FOREST)
        .corner_radius(13)
        .inner_margin(Margin::same(pad));
    layout::full_width_frame(ui, frame, |ui| {
        if beside_map {
            ui.set_min_height(INTRO_HEIGHT_BESIDE_MAP - frame.total_margin().sum().y);
        }
        ui.add_space(10.0);
        ui.label(theme::text(
            "Is today's weather normal?",
            theme::display(if width > 490.0 { 61.0 } else { 45.0 }),
            ON_FOREST,
        ));
        ui.add_space(6.0);
        ui.label(theme::text(
            "See what today's date was like in previous years, and how far today differs from the average",
            theme::sans(15.0),
            ON_FOREST_MUTED,
        ));
        ui.add_space(18.0);
        ui.label(theme::kicker("START WITH A LOCATION", ON_FOREST));
        let search_size = vec2(ui.available_width(), 47.0);
        let mut choice = search.show(ui, search_size, focus_search);
        ui.add_space(7.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::text("Try", theme::strong(12.0), ON_FOREST_MUTED));
            for place in PLACES {
                if theme::chip(ui, place.city, false).clicked() {
                    choice = Some(place);
                }
            }
        });
        choice
    })
    .inner
}
