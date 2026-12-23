//! The start page: city search and a world map.

use crate::{
    app::Action,
    catalog::{Place, PLACES},
    layout,
    map::Atlas,
    search::PlaceSearch,
    theme::{self, FOREST, ON_FOREST, ON_FOREST_MUTED},
};
use eframe::egui::{vec2, Frame, InnerResponse, Margin, Ui};

/// From this width the intro card and the map sit side by side; narrower, they stack.
const SIDE_BY_SIDE_MIN_WIDTH: f32 = 890.0;

pub(crate) fn show(
    ui: &mut Ui,
    search: &mut PlaceSearch,
    atlas: &mut Atlas,
    focus_search: bool,
) -> Option<Action> {
    let place = if ui.available_width() >= SIDE_BY_SIDE_MIN_WIDTH {
        layout::columns(ui, [0.465, 0.535], 16.0, |[intro, map]| {
            let search = intro_card(intro, search, focus_search);
            let from_map = atlas.fitted_card(map, None, search.response.rect.height());
            search.inner.or(from_map)
        })
    } else {
        let from_search = intro_card(ui, search, focus_search).inner;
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
) -> InnerResponse<Option<&'static Place>> {
    let width = ui.available_width();
    let short = ui.ctx().screen_rect().height() < 450.0;
    let (pad, headline, search_height) = if short {
        (14, if width > 455.0 { 42.0 } else { 34.0 }, 38.0)
    } else if width > 490.0 {
        (28, 61.0, 47.0)
    } else {
        (19, 45.0, 47.0)
    };
    let frame = Frame::new()
        .fill(FOREST)
        .corner_radius(13)
        .inner_margin(Margin::same(pad));
    layout::full_width_frame(ui, frame, |ui| {
        if !short {
            ui.add_space(10.0);
        }
        ui.label(theme::text(
            "Is today's weather normal?",
            theme::display(headline),
            ON_FOREST,
        ));
        ui.add_space(6.0);
        ui.label(theme::text(
            "See what today's date was like in previous years, and how far today differs from the average",
            theme::sans(15.0),
            ON_FOREST_MUTED,
        ));
        ui.add_space(if short { 8.0 } else { 18.0 });
        ui.label(theme::kicker("START WITH A LOCATION", ON_FOREST));
        let search_size = vec2(ui.available_width(), search_height);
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
}
