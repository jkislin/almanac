//! The start page: city search, a world map, and a short tour of Alnomac.

use crate::{
    app::Action,
    catalog::{self, Place},
    icons::Icon,
    layout,
    map::Atlas,
    search::PlaceSearch,
    theme::{self, FOREST, ON_FOREST, ON_FOREST_MUTED},
    APP_NAME,
};
use eframe::egui::{vec2, Color32, Frame, Margin, Sense, Ui};

/// From this width the intro card and the map sit side by side; narrower, they stack.
const SIDE_BY_SIDE_MIN_WIDTH: f32 = 890.0;
/// From this width the three feature cards share a row.
const FEATURE_ROW_MIN_WIDTH: f32 = 700.0;
/// Side by side, the intro card stretches to about the height of the map card.
const INTRO_HEIGHT_BESIDE_MAP: f32 = 457.0;
const SUN: Color32 = Color32::from_rgb(237, 195, 130);

/// A short description of one feature, drawn below the intro and map.
struct Feature {
    number: &'static str,
    icon: Icon,
    heading: &'static str,
    detail: &'static str,
}

const FEATURES: [Feature; 3] = [
    Feature {
        number: "01",
        icon: Icon::Up,
        heading: "Temperature extremes",
        detail: "See the warmest and coldest daily highs and lows and the years they occurred.",
    },
    Feature {
        number: "02",
        icon: Icon::Calendar,
        heading: "What’s typical",
        detail: "Compare the daily high, low, and precipitation with the same day’s \
                 historical averages.",
    },
    Feature {
        number: "03",
        icon: Icon::Clock,
        heading: "This day in other years",
        detail: "Jump to another instance or chart the day’s highs and lows across the archive.",
    },
];

pub(crate) fn show(
    ui: &mut Ui,
    search: &mut PlaceSearch,
    atlas: &mut Atlas,
    focus_search: bool,
) -> Option<Action> {
    let place = if ui.available_width() >= SIDE_BY_SIDE_MIN_WIDTH {
        layout::columns(ui, &[0.465, 0.535], 16.0, |columns| {
            let from_search = intro_card(&mut columns[0], search, focus_search, true);
            let from_map = atlas.card(&mut columns[1], None, 316.0);
            from_search.or(from_map)
        })
    } else {
        let from_search = intro_card(ui, search, focus_search, false);
        ui.add_space(12.0);
        let from_map = atlas.card(ui, None, 245.0);
        from_search.or(from_map)
    };

    let colors = theme::colors(ui);
    ui.add_space(19.0);
    ui.label(theme::kicker(
        format!("INSIDE {}", APP_NAME.to_ascii_uppercase()),
        colors.green,
    ));
    ui.add_space(2.0);
    feature_cards(ui);
    ui.add_space(10.0);
    ui.label(theme::text(
        "Prototype only. All weather readings, averages, and records are simulated.",
        theme::sans(11.5),
        colors.muted,
    ));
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
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(10.0, 15.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.1, SUN);
            ui.label(theme::kicker("THE DAILY WEATHER ARCHIVE", ON_FOREST_MUTED));
        });
        ui.add_space(10.0);
        ui.label(theme::text(
            "Is this weather\nnormal?",
            theme::display(if width > 490.0 { 65.0 } else { 53.0 }),
            ON_FOREST,
        ));
        ui.add_space(6.0);
        ui.label(theme::text(
            "Look up a place to see what’s typical for the day, how far it’s strayed, \
                 and what happened on this date in years past.",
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
            for place in catalog::featured() {
                if theme::chip(ui, place.city, false).clicked() {
                    choice = Some(place);
                }
            }
        });
        choice
    })
    .inner
}

fn feature_cards(ui: &mut Ui) {
    if ui.available_width() >= FEATURE_ROW_MIN_WIDTH {
        layout::columns(ui, &[1.0 / 3.0; 3], 12.0, |columns| {
            for (column, feature) in columns.iter_mut().zip(&FEATURES) {
                feature_card(column, feature);
            }
        });
    } else {
        for feature in &FEATURES {
            feature_card(ui, feature);
            ui.add_space(5.0);
        }
    }
}

fn feature_card(ui: &mut Ui, feature: &Feature) {
    let colors = theme::colors(ui);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(13, 10));
    layout::full_width_frame(ui, frame, |ui| {
        ui.set_min_height(96.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(23.0, 23.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 11.0, colors.mint);
            feature
                .icon
                .paint(ui.painter(), rect.center(), 14.0, colors.green);
            ui.label(theme::kicker(feature.number, colors.green));
        });
        ui.label(theme::text(
            feature.heading,
            theme::display(22.0),
            colors.ink,
        ));
        ui.label(theme::text(feature.detail, theme::sans(12.0), colors.muted));
    });
}
