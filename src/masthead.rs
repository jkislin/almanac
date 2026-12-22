//! The bar across the top of every page: brand, Home, city search, data notice, unit toggle and
//! light/dark switch.

use crate::{
    app::Action,
    archive::Units,
    icons::{self, Icon},
    layout::{self, PAGE_SIDE_MARGIN},
    search::PlaceSearch,
    theme, APP_NAME,
};
use eframe::egui::{
    vec2, Button, Context, Frame, Margin, Sense, Theme, TopBottomPanel, Ui, WidgetInfo, WidgetType,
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

/// Shows the bar. City controls (Home, search and units) only appear with a city open.
pub(crate) fn show(
    ctx: &Context,
    search: &mut PlaceSearch,
    city_units: Option<Units>,
    focus_search: bool,
) -> Option<Action> {
    let search_below = city_units.is_some() && ctx.screen_rect().width() < WIDE_MIN_WIDTH;
    let height = if search_below {
        HEIGHT_WITH_SEARCH_ROW
    } else {
        HEIGHT
    };
    let style = ctx.style();
    TopBottomPanel::top("masthead")
        .exact_height(height)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(style.visuals.window_fill)
                .stroke(style.visuals.window_stroke)
                .inner_margin(Margin::symmetric(PAGE_SIDE_MARGIN, 8)),
        )
        .show(ctx, |ui| {
            layout::centered_page(ui, |ui| {
                let action = main_row(ui, city_units, search, search_below, focus_search);
                if search_below {
                    ui.add_space(4.0);
                    search_row(ui, search, focus_search).or(action)
                } else {
                    action
                }
            })
        })
        .inner
}

fn main_row(
    ui: &mut Ui,
    city_units: Option<Units>,
    search: &mut PlaceSearch,
    search_below: bool,
    focus_search: bool,
) -> Option<Action> {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        brand(ui);
        let home = city_units.is_some()
            && theme::chip(ui, "Home", false)
                .on_hover_text("Return to the start page")
                .clicked();

        let controls = layout::right_to_left(ui, |ui| {
            let appearance = if search_below { None } else { theme_toggle(ui) };
            let units = city_units.and_then(|units| unit_toggle(ui, units));
            if !search_below {
                demo_badge(ui);
            }
            let place = if city_units.is_some() && !search_below {
                let width = ui.available_width().min(SEARCH_MAX_WIDTH);
                search.show(ui, vec2(width, SEARCH_HEIGHT), focus_search)
            } else {
                None
            };
            place
                .map(Action::OpenPlace)
                .or(units.map(Action::SetUnits))
                .or(appearance.map(Action::SetTheme))
        });
        controls.or(home.then_some(Action::GoHome))
    })
    .inner
}

/// The narrow-window row. Home and the units stay above it.
fn search_row(ui: &mut Ui, search: &mut PlaceSearch, focus_search: bool) -> Option<Action> {
    ui.horizontal(|ui| {
        let width = ui.available_width() - BADGE_AND_SWITCH_ROOM;
        let place = search.show(ui, vec2(width, SEARCH_HEIGHT), focus_search);
        let appearance = layout::right_to_left(ui, |ui| {
            let next_theme = theme_toggle(ui);
            demo_badge(ui);
            next_theme.map(Action::SetTheme)
        });
        appearance.or(place.map(Action::OpenPlace))
    })
    .inner
}

fn brand(ui: &mut Ui) {
    let (mark, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
    icons::brand_mark(ui.painter(), mark);
    ui.label(theme::text(
        APP_NAME,
        theme::display(23.0),
        theme::colors(ui).ink,
    ));
}

/// The °C and °F buttons in right-to-left layout order.
fn unit_toggle(ui: &mut Ui, current: Units) -> Option<Units> {
    let mut chosen = None;
    for (units, hint) in [
        (Units::Metric, "Celsius and millimeters"),
        (Units::Imperial, "Fahrenheit and inches"),
    ] {
        if theme::chip(ui, units.degree_unit(), current == units)
            .on_hover_text(hint)
            .clicked()
        {
            chosen = Some(units);
        }
    }
    chosen
}

/// The sun or moon button. It pictures the mode a click switches to.
fn theme_toggle(ui: &mut Ui) -> Option<Theme> {
    let (target, icon, label) = match ui.ctx().theme() {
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
