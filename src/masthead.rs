//! The bar across the top of every page: brand, Home, city search, weather status, unit toggle and
//! light/dark switch.

use crate::{
    APP_NAME,
    app::Action,
    archive::Units,
    icons::Icon,
    layout::{self, PAGE_SIDE_MARGIN},
    search::PlaceSearch,
    theme,
    weather_data::Availability,
};
use eframe::egui::{
    Button, Context, Frame, Margin, Theme, TopBottomPanel, Ui, WidgetInfo, WidgetType, vec2,
};

/// Below this window width the search field moves to its own row under the brand.
const WIDE_MIN_WIDTH: f32 = 760.0;
const HEIGHT: f32 = 54.0;
const HEIGHT_WITH_SEARCH_ROW: f32 = 98.0;
const SEARCH_HEIGHT: f32 = 36.0;
const SEARCH_MAX_WIDTH: f32 = 340.0;

#[derive(Clone, Copy)]
pub(crate) struct CityControls {
    pub(crate) units: Units,
    pub(crate) availability: Availability,
}

/// Shows the bar. City controls (Home, search and units) only appear with a city open.
pub(crate) fn show(
    ctx: &Context,
    search: &mut PlaceSearch,
    city: Option<CityControls>,
    focus_search: bool,
) -> Option<Action> {
    let search_below = city.is_some() && ctx.screen_rect().width() < WIDE_MIN_WIDTH;
    let height = if search_below {
        HEIGHT_WITH_SEARCH_ROW
    } else {
        HEIGHT
    };
    let frame = {
        let style = ctx.style();
        Frame::new()
            .fill(style.visuals.window_fill)
            .stroke(style.visuals.window_stroke)
            .inner_margin(Margin::symmetric(PAGE_SIDE_MARGIN, 8))
    };
    TopBottomPanel::top("masthead")
        .exact_height(height)
        .show_separator_line(false)
        .frame(frame)
        .show(ctx, |ui| {
            layout::centered_page(ui, |ui| {
                let action = main_row(ui, city, search, search_below, focus_search);
                if let Some(city) = city.filter(|_| search_below) {
                    ui.add_space(4.0);
                    search_row(ui, search, city.availability, focus_search).or(action)
                } else {
                    action
                }
            })
        })
        .inner
}

fn main_row(
    ui: &mut Ui,
    city: Option<CityControls>,
    search: &mut PlaceSearch,
    search_below: bool,
    focus_search: bool,
) -> Option<Action> {
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(theme::text(
            APP_NAME,
            theme::display(23.0),
            theme::colors(ui).ink,
        ));
        let home = city.is_some()
            && theme::chip(ui, "Home", false)
                .on_hover_text("Return to the start page")
                .clicked();

        let controls = layout::right_to_left(ui, |ui| {
            let appearance = theme_toggle(ui);
            let units = city.and_then(|city| unit_toggle(ui, city.units));
            let place = city.filter(|_| !search_below).and_then(|city| {
                weather_status(ui, city.availability);
                let width = ui.available_width().min(SEARCH_MAX_WIDTH);
                search.show(ui, vec2(width, SEARCH_HEIGHT), focus_search)
            });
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
fn search_row(
    ui: &mut Ui,
    search: &mut PlaceSearch,
    availability: Availability,
    focus_search: bool,
) -> Option<Action> {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        layout::right_to_left(ui, |ui| {
            weather_status(ui, availability);
            let width = ui.available_width();
            search
                .show(ui, vec2(width, SEARCH_HEIGHT), focus_search)
                .map(Action::OpenPlace)
        })
    })
    .inner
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

fn weather_status(ui: &mut Ui, availability: Availability) {
    let colors = theme::colors(ui);
    let (label, hint, color) = match availability {
        Availability::Available => return,
        Availability::Loading => (
            "Loading…",
            "Loading weather reports and forecasts.",
            colors.muted,
        ),
        Availability::Unavailable => (
            "Unavailable",
            "No weather data are available right now.",
            colors.hot,
        ),
    };
    ui.label(theme::text(label, theme::sans(11.0), color))
        .on_hover_text(hint);
}
