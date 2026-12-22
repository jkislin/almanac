//! The bar across the top of every page: brand, Home, city search, data notice, unit toggle and
//! light/dark switch.

use crate::{
    action::Action,
    archive::Units,
    icons::{self, Icon},
    layout::{self, MAX_CONTENT_WIDTH},
    search::PlaceSearch,
    theme::{self, Palette},
};
use eframe::egui::{
    vec2, Align, Button, Context, Frame, Layout, Margin, Sense, Stroke, Theme, TopBottomPanel, Ui,
    WidgetInfo, WidgetType,
};

/// Below this window width the search field moves to its own row under the brand.
const WIDE_MIN_WIDTH: f32 = 720.0;
const HEIGHT: f32 = 54.0;
const HEIGHT_WITH_SEARCH_ROW: f32 = 98.0;
const SEARCH_HEIGHT: f32 = 36.0;
const SEARCH_MAX_WIDTH: f32 = 340.0;
/// Room the data badge and the theme switch take beside the search field when the field has its
/// own row.
const BADGE_AND_SWITCH_ROOM: f32 = 179.0;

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
    let colors = Palette::of(&ctx.style().visuals);
    let theme = ctx.theme();
    TopBottomPanel::top("masthead")
        .exact_height(height)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(colors.card)
                .stroke(Stroke::new(1.0, colors.line))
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
                        if wide || !viewing_city {
                            if let Some(chosen) = theme_toggle(ui, theme) {
                                action = Some(Action::SetTheme(chosen));
                            }
                        }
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
                    // Home and the units fill the first row, so the badge and theme switch go
                    // beside the search field on the second.
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let width = ui.available_width() - BADGE_AND_SWITCH_ROOM;
                        if let Some(place) = search.show(ui, width, SEARCH_HEIGHT, focus_search) {
                            action = Some(Action::OpenPlace(place));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(chosen) = theme_toggle(ui, theme) {
                                action = Some(Action::SetTheme(chosen));
                            }
                            demo_badge(ui);
                        });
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
    ui.label(theme::text(
        "Weather Almanac",
        theme::display(23.0),
        theme::colors(ui).ink,
    ));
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

/// The sun or moon button. It pictures the mode a click switches to.
fn theme_toggle(ui: &mut Ui, current: Theme) -> Option<Theme> {
    let (target, icon, label) = match current {
        Theme::Light => (Theme::Dark, Icon::Moon, "Switch to dark mode"),
        Theme::Dark => (Theme::Light, Icon::Sun, "Switch to light mode"),
    };
    let button = Button::new("").min_size(vec2(32.0, 32.0)).corner_radius(7);
    let response = ui.add(button);
    icon.paint(
        ui.painter(),
        response.rect.center(),
        18.0,
        theme::colors(ui).ink,
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    response.on_hover_text(label).clicked().then_some(target)
}

fn demo_badge(ui: &mut Ui) {
    let colors = theme::colors(ui);
    theme::badge(
        ui,
        theme::kicker("SIMULATED DATA", colors.green),
        colors.mint,
    );
}
