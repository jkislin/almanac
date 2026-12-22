//! The location atlas: an interactive, offline world map inside a titled card.

mod projection;
mod view;
mod world;

#[cfg(test)]
mod tests;

use crate::{
    catalog::{Place, PLACES},
    layout, theme,
};
use eframe::egui::{Frame, Margin, Ui};
use view::MapView;
use world::WorldMap;

/// Bundled geography and the current pan and zoom, shared by both pages.
pub(crate) struct Atlas {
    world: WorldMap,
    view: MapView,
}

impl Atlas {
    pub(crate) fn new() -> Self {
        Self {
            world: WorldMap::load(),
            view: MapView::default(),
        }
    }

    /// Centers and zooms the map on `place`.
    pub(crate) fn focus_on(&mut self, place: &Place) {
        self.view.focus(place);
    }

    /// Back to the whole-world view.
    pub(crate) fn reset_view(&mut self) {
        self.view = MapView::default();
    }

    /// Shows the card, with `selected` highlighted. Returns the city whose pin was clicked.
    pub(crate) fn card(
        &mut self,
        ui: &mut Ui,
        selected: Option<&Place>,
        map_height: f32,
    ) -> Option<&'static Place> {
        let frame = theme::card(ui);
        let margin = if selected.is_some() { 12 } else { 15 };
        let header = Frame::new().inner_margin(Margin::symmetric(margin, 9));
        layout::full_width_frame(ui, frame, |ui| {
            layout::full_width_frame(ui, header, |ui| card_header(ui, selected));
            let picked = self.view.show(ui, &self.world, map_height, selected);
            Frame::new()
                .inner_margin(Margin::symmetric(margin, 7))
                .show(ui, card_caption);
            picked
        })
        .inner
    }
}

fn card_header(ui: &mut Ui, selected: Option<&Place>) {
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        ui.label(theme::kicker("LOCATION ATLAS", colors.green));
        if selected.is_none() {
            layout::right_to_left(ui, |ui| {
                theme::badge(
                    ui,
                    theme::kicker(format!("{} DEMO CITIES", PLACES.len()), colors.green),
                    colors.mint,
                );
            });
        }
    });
    ui.label(theme::text(
        selected.map_or("Explore the map", |place| place.city),
        theme::display(27.0),
        colors.ink,
    ));
    if let Some(place) = selected {
        ui.label(theme::text(
            coordinates(place),
            theme::sans(12.0),
            colors.muted,
        ));
    }
}

fn card_caption(ui: &mut Ui) {
    let colors = theme::colors(ui);
    ui.label(theme::text(
        "Drag to pan · + / − to zoom · Select a dot to open",
        theme::sans(11.0),
        colors.muted,
    ));
    ui.label(theme::text(
        "Basemap: Natural Earth",
        theme::sans(10.5),
        colors.muted,
    ));
}

/// For example "47.61° N  ·  122.33° W".
fn coordinates(place: &Place) -> String {
    let (latitude, longitude) = (place.latitude, place.longitude);
    format!(
        "{:.2}° {}  ·  {:.2}° {}",
        latitude.abs(),
        if latitude < 0.0 { "S" } else { "N" },
        longitude.abs(),
        if longitude < 0.0 { "W" } else { "E" }
    )
}
