//! The bar across the top of every page: brand, Home, city search, data mode, unit toggle and
//! light/dark switch.

use crate::{
    app::Action,
    archive::{DataMode, Units},
    icons::{self, Icon},
    layout::{self, PAGE_SIDE_MARGIN},
    search::PlaceSearch,
    theme, APP_NAME,
};
use eframe::egui::{
    pos2, vec2, Button, Context, Frame, Margin, Sense, Theme, TopBottomPanel, Ui, WidgetInfo,
    WidgetType,
};

/// Below this window width the search field moves to its own row under the brand.
const WIDE_MIN_WIDTH: f32 = 760.0;
const HEIGHT: f32 = 54.0;
const HEIGHT_WITH_SEARCH_ROW: f32 = 98.0;
const SEARCH_HEIGHT: f32 = 36.0;
const SEARCH_MAX_WIDTH: f32 = 340.0;

#[derive(Clone, Copy)]
pub(crate) enum RealNotice {
    Loading,
    Unavailable,
}

impl RealNotice {
    fn label(self) -> &'static str {
        match self {
            Self::Loading => "Loading…",
            Self::Unavailable => "Unavailable",
        }
    }
}

/// Shows the bar. City controls (Home, search and units) only appear with a city open.
pub(crate) fn show(
    ctx: &Context,
    search: &mut PlaceSearch,
    city_units: Option<Units>,
    data_mode: DataMode,
    notice: Option<RealNotice>,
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
                let action = main_row(
                    ui,
                    city_units,
                    data_mode,
                    notice,
                    search,
                    search_below,
                    focus_search,
                );
                if search_below {
                    ui.add_space(4.0);
                    search_row(ui, search, data_mode, notice, focus_search).or(action)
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
    data_mode: DataMode,
    notice: Option<RealNotice>,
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
            let mode = if search_below {
                None
            } else {
                data_mode_toggle(ui, data_mode, notice)
            };
            let place = if city_units.is_some() && !search_below {
                let width = ui.available_width().min(SEARCH_MAX_WIDTH);
                search.show(ui, vec2(width, SEARCH_HEIGHT), data_mode, focus_search)
            } else {
                None
            };
            place
                .map(Action::OpenPlace)
                .or(mode)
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
    data_mode: DataMode,
    notice: Option<RealNotice>,
    focus_search: bool,
) -> Option<Action> {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        layout::right_to_left(ui, |ui| {
            let appearance = theme_toggle(ui).map(Action::SetTheme);
            let mode = data_mode_toggle(ui, data_mode, notice);
            let width = ui.available_width();
            search
                .show(ui, vec2(width, SEARCH_HEIGHT), data_mode, focus_search)
                .map(Action::OpenPlace)
                .or(mode)
                .or(appearance)
        })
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

/// A session-wide choice. The reading panels never silently fall back to demo weather.
fn data_mode_toggle(ui: &mut Ui, current: DataMode, notice: Option<RealNotice>) -> Option<Action> {
    let demo = current == DataMode::Demo;
    let demo_button =
        theme::chip(ui, "Demo data", demo).on_hover_text("Use simulated weather data");
    demo_button
        .widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, demo, "Demo data"));
    let real_clicked = real_data_button(ui, !demo, notice.filter(|_| !demo));
    if demo && real_clicked {
        Some(Action::SetDataMode(DataMode::Real))
    } else if !demo && demo_button.clicked() {
        Some(Action::SetDataMode(DataMode::Demo))
    } else {
        None
    }
}

fn real_data_button(ui: &mut Ui, selected: bool, notice: Option<RealNotice>) -> bool {
    let colors = theme::colors(ui);
    let title_color = if selected { colors.green } else { colors.ink };
    let painter = ui.painter();
    let title = painter.layout_no_wrap("Real data".to_owned(), theme::strong(12.0), title_color);
    let longest = painter.layout_no_wrap("Unavailable".to_owned(), theme::sans(10.0), colors.hot);
    let status = notice.map(|notice| {
        painter.layout_no_wrap(notice.label().to_owned(), theme::sans(10.0), colors.hot)
    });

    // Fit the status inside the existing button, so neither the masthead nor its neighbors shift.
    let width = title.size().x.max(longest.size().x) + 2.0 * ui.spacing().button_padding.x;
    let response = ui.add(
        Button::new("")
            .min_size(vec2(width, ui.spacing().interact_size.y))
            .selected(selected)
            .corner_radius(7),
    );
    response.widget_info(|| {
        let label = match notice {
            Some(RealNotice::Loading) => "Real data loading",
            Some(RealNotice::Unavailable) => "Real data unavailable",
            None => "Real data",
        };
        WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label)
    });

    let painter = ui.painter();
    let center = response.rect.center();
    let title_height = title.size().y;
    let status_height = status.as_ref().map_or(0.0, |status| status.size().y);
    let top = center.y - (title_height + status_height) / 2.0;
    let text_left = |width| center.x - width / 2.0;
    painter.galley(pos2(text_left(title.size().x), top), title, title_color);
    if let Some(status) = status {
        painter.galley(
            pos2(text_left(status.size().x), top + title_height),
            status,
            colors.hot,
        );
    }
    response
        .on_hover_text(match notice {
            Some(RealNotice::Loading) => "Loading observed weather from NOAA and NWS.",
            Some(RealNotice::Unavailable) => {
                "The station data are unavailable. Demo data still work offline."
            }
            None => "Use observed weather from NOAA and NWS.",
        })
        .clicked()
}
