//! The location atlas: an interactive, offline world map with controls and a footer.

mod projection;
mod view;
mod world;

#[cfg(test)]
mod tests;

use crate::{
    archive::DataMode,
    catalog::{self, Place},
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
        mode: DataMode,
    ) -> Option<&'static Place> {
        // Inset the untitled city map so it clears the card's rounded corners.
        let frame = theme::card(ui).inner_margin(if selected.is_some() { 6 } else { 0 });
        layout::full_width_frame(ui, frame, |ui| {
            if selected.is_none() {
                let header = Frame::new().inner_margin(Margin::symmetric(15, 9));
                layout::full_width_frame(ui, header, |ui| home_header(ui, mode));
            }
            let picked = self.view.show(ui, &self.world, map_height, selected, mode);
            let margin = if selected.is_some() {
                Margin::symmetric(7, 5)
            } else {
                Margin::symmetric(15, 7)
            };
            Frame::new()
                .inner_margin(margin)
                .show(ui, |ui| card_caption(ui, selected));
            picked
        })
        .inner
    }
}

fn home_header(ui: &mut Ui, mode: DataMode) {
    let colors = theme::colors(ui);
    let count = catalog::cities(mode).count();
    ui.horizontal(|ui| {
        ui.label(theme::text(
            "Explore the map",
            theme::display(27.0),
            colors.ink,
        ));
        layout::right_to_left(ui, |ui| {
            theme::badge(
                ui,
                theme::kicker(format!("{count} CITIES"), colors.green),
                colors.mint,
            );
        });
    });
}

fn card_caption(ui: &mut Ui, selected: Option<&Place>) {
    let colors = theme::colors(ui);
    ui.label(theme::text(
        "Drag to pan · + / − to zoom · Select a dot to open",
        theme::sans(11.0),
        colors.muted,
    ));
    let attribution = theme::text("Basemap: Natural Earth", theme::sans(10.5), colors.muted);
    if let Some(place) = selected {
        ui.spacing_mut().interact_size.y = 15.0;
        ui.horizontal(|ui| {
            ui.label(theme::text(
                coordinates(place),
                theme::sans(11.5),
                colors.muted,
            ));
            layout::right_to_left(ui, |ui| ui.label(attribution));
        });
    } else {
        ui.label(attribution);
    }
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
