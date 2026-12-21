//! The bar across the top of every page: brand, Home, city search, data notice and unit toggle.

use crate::{
    action::Action,
    archive::Units,
    icons,
    layout::{self, MAX_CONTENT_WIDTH},
    search::PlaceSearch,
    theme::{self, CARD, GREEN, INK, LINE, MINT},
};
use eframe::egui::{
    vec2, Align, Context, Frame, Layout, Margin, Sense, Stroke, TopBottomPanel, Ui,
};

/// Below this window width the search field moves to its own row under the brand.
const WIDE_MIN_WIDTH: f32 = 720.0;
const HEIGHT: f32 = 54.0;
const HEIGHT_WITH_SEARCH_ROW: f32 = 98.0;
const SEARCH_HEIGHT: f32 = 36.0;
const SEARCH_MAX_WIDTH: f32 = 340.0;
/// Room the data badge takes beside the search field when the field has its own row.
const BADGE_ROOM: f32 = 137.0;

/// Shows the bar. `viewing_city` is false on the start page, where Home, search and units are hidden.
pub fn show(
    ctx: &Context,
    search: &mut PlaceSearch,
    units: Units,
    viewing_city: bool,
    focus_search: bool,
) -> Option<Action> {
    let wide = ctx.screen_rect().width() >= WIDE_MIN_WIDTH;
    let height = if viewing_city && !wide {
        HEIGHT_WITH_SEARCH_ROW
    } else {
        HEIGHT
    };
    TopBottomPanel::top("masthead")
        .exact_height(height)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, LINE))
                .inner_margin(Margin::symmetric(19, 8)),
        )
        .show(ctx, |ui| {
            layout::centered(ui, MAX_CONTENT_WIDTH, |ui| {
                let mut action = None;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    brand(ui);
                    if viewing_city
                        && theme::chip(ui, "Home", false)
                            .on_hover_text("Return to the start page")
                            .clicked()
                    {
                        action = Some(Action::GoHome);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if viewing_city {
                            if let Some(chosen) = unit_toggle(ui, units) {
                                action = Some(Action::SetUnits(chosen));
                            }
                        }
                        if wide || !viewing_city {
                            demo_badge(ui);
                        }
                        if viewing_city && wide {
                            let width = ui.available_width().min(SEARCH_MAX_WIDTH);
                            if let Some(place) = search.show(ui, width, SEARCH_HEIGHT, focus_search)
                            {
                                action = Some(Action::OpenPlace(place));
                            }
                        }
                    });
                });
                if viewing_city && !wide {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let width = ui.available_width() - BADGE_ROOM;
                        if let Some(place) = search.show(ui, width, SEARCH_HEIGHT, focus_search) {
                            action = Some(Action::OpenPlace(place));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), demo_badge);
                    });
                }
                action
            })
        })
        .inner
}

fn brand(ui: &mut Ui) {
    let (mark, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
    icons::brand_mark(ui.painter(), mark);
    ui.label(theme::text("Weather Almanac", theme::display(23.0), INK));
}

/// The °C and °F buttons. They are added right to left, so °C ends up on the far right.
fn unit_toggle(ui: &mut Ui, current: Units) -> Option<Units> {
    let mut chosen = None;
    for (units, label, hint) in [
        (Units::Metric, "°C", "Celsius and millimeters"),
        (Units::Imperial, "°F", "Fahrenheit and inches"),
    ] {
        if theme::chip(ui, label, current == units)
            .on_hover_text(hint)
            .clicked()
        {
            chosen = Some(units);
        }
    }
    chosen
}

fn demo_badge(ui: &mut Ui) {
    theme::badge(ui, theme::kicker("SIMULATED DATA", GREEN), MINT);
}
