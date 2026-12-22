//! The location atlas: an interactive, offline world map inside a titled card.

mod projection;
mod view;
mod world;

#[cfg(test)]
mod tests;

use crate::{
    catalog::{Place, PLACES},
    theme,
};
use eframe::egui::{Align, Frame, Layout, Margin, Ui};
use view::MapView;
use world::WorldMap;

pub struct Atlas {
    world: WorldMap,
    view: MapView,
}

impl Atlas {
    pub fn new() -> Self {
        Self {
            world: WorldMap::load(),
            view: MapView::default(),
        }
    }

    /// Centers and zooms the map on `place`.
    pub fn focus_on(&mut self, place: &Place) {
        self.view.focus(place);
    }

    /// Back to the whole-world view.
    pub fn reset_view(&mut self) {
        self.view = MapView::default();
    }

    /// Shows the card, with `selected` highlighted. Returns the city whose pin was clicked.
    pub fn card(
        &mut self,
        ui: &mut Ui,
        selected: Option<&Place>,
        map_height: f32,
    ) -> Option<&'static Place> {
        let width = ui.available_width();
        theme::card(ui)
            .show(ui, |ui| {
                ui.set_width(width - 2.0);
                let margin = if selected.is_some() { 12 } else { 15 };
                Frame::new()
                    .inner_margin(Margin::symmetric(margin, 9))
                    .show(ui, |ui| {
                        ui.set_width(width - 2.0 - 2.0 * f32::from(margin));
                        card_header(ui, selected);
                    });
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
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
    format!(
        "{:.2}° {}  ·  {:.2}° {}",
        place.lat.abs(),
        if place.lat < 0.0 { "S" } else { "N" },
        place.lon.abs(),
        if place.lon < 0.0 { "W" } else { "E" }
    )
}
