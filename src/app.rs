//! Application state and frame loop. Screens describe what the user clicked with an [`Action`].

use crate::{
    archive::{BaselinePeriod, DataMode, Units},
    catalog::{self, Place},
    dashboard,
    layout::{self, PAGE_SIDE_MARGIN},
    map::Atlas,
    masthead,
    search::PlaceSearch,
    selection::Selection,
    theme,
    weather_data::{Availability, DailySource, StationWeather, WeatherData},
    welcome,
};
use chrono::{DateTime, NaiveDate, Utc};
use eframe::egui::{CentralPanel, Context, Frame, Key, Margin, Modifiers, ScrollArea, Theme, Ui};
use std::time::Duration;

#[cfg(test)]
mod tests;

/// A request from a screen to change the page, date, view, or display settings.
pub(crate) enum Action {
    GoHome,
    /// Open a city on its current local day.
    OpenPlace(&'static Place),
    OpenDate(NaiveDate),
    SetDataMode(DataMode),
    SetDailySource(DailySource),
    SetComparisonPeriod(BaselinePeriod),
    SetHistoryOverlay(BaselinePeriod, bool),
    SetUnits(Units),
    SetTheme(Theme),
    ScrollToTop,
}

/// The Alnomac desktop application.
pub struct Alnomac {
    atlas: Atlas,
    search: PlaceSearch,
    /// The city being viewed; `None` on the start page.
    selection: Option<Selection>,
    data_mode: DataMode,
    daily_source: DailySource,
    weather: WeatherData,
    units: Units,
    comparison_period: BaselinePeriod,
    history_overlays: dashboard::Overlays,
    /// Set when the next frame should start with the page scrolled to the top.
    scroll_to_top: bool,
}

impl Alnomac {
    /// Creates the app and installs its fonts and styles into the eframe context.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_context(&cc.egui_ctx, WeatherData::new())
    }

    fn with_context(ctx: &Context, weather: WeatherData) -> Self {
        theme::install(ctx);
        Self {
            atlas: Atlas::new(),
            search: PlaceSearch::default(),
            selection: None,
            data_mode: DataMode::default(),
            daily_source: DailySource::default(),
            weather,
            units: Units::default(),
            comparison_period: BaselinePeriod::default(),
            history_overlays: dashboard::Overlays::default(),
            scroll_to_top: false,
        }
    }

    /// Runs one frame. The clock is passed in so tests can control it.
    fn show(&mut self, ctx: &Context, now: DateTime<Utc>) {
        if let Some(selection) = &mut self.selection {
            selection.refresh_today(now, self.data_mode);
            // Keep the city's local date current even if the window is left idle.
            ctx.request_repaint_after(Duration::from_secs(30));
        }
        let focus_search = ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K));

        let city_units = self.selection.as_ref().map(|_| self.units);
        let notice = self.weather_notice();
        if let Some(action) = masthead::show(
            ctx,
            &mut self.search,
            city_units,
            self.data_mode,
            notice,
            focus_search,
        ) {
            self.apply(action, now, ctx);
        }
        if self.data_mode == DataMode::Real {
            if let Some(selection) = &self.selection {
                let context = ctx.clone();
                self.weather.refresh(
                    selection.place(),
                    selection.date(),
                    selection.today(),
                    now,
                    move || context.request_repaint(),
                );
            }
        }
        if let Some(action) = self.show_page(ctx, now, focus_search) {
            self.apply(action, now, ctx);
        }
    }

    fn weather_notice(&self) -> Option<masthead::RealNotice> {
        let selection = self.selection.as_ref()?;
        let station = station_weather(&self.weather, selection, self.data_mode)?;
        match station.availability(selection.date()) {
            Availability::Available => None,
            Availability::Loading => Some(masthead::RealNotice::Loading),
            Availability::Unavailable => Some(masthead::RealNotice::Unavailable),
        }
    }

    /// The scrolling area below the masthead: the city page, or the start page.
    fn show_page(
        &mut self,
        ctx: &Context,
        now: DateTime<Utc>,
        focus_search: bool,
    ) -> Option<Action> {
        let mut scroll = ScrollArea::vertical()
            .id_salt("page-scroll")
            .auto_shrink([false, false])
            .animated(false);
        if std::mem::take(&mut self.scroll_to_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let top_margin = if self.selection.is_some() { 10 } else { 18 };
        let page_color = ctx.style().visuals.panel_fill;
        let page_margin = Margin {
            left: PAGE_SIDE_MARGIN,
            right: PAGE_SIDE_MARGIN,
            top: top_margin,
            bottom: 18,
        };
        CentralPanel::default()
            .frame(Frame::new().fill(page_color))
            .show(ctx, |ui| {
                // Keep the page's scroll handle visible in the gutter.
                if self.selection.is_some() {
                    let style = &mut ui.style_mut().spacing.scroll;
                    style.floating_width = 5.0;
                    style.dormant_handle_opacity = 0.65;
                }
                scroll
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(page_margin)
                            .show(ui, |ui| {
                                layout::centered_page(ui, |ui| {
                                    self.page_contents(ui, now, focus_search)
                                })
                            })
                            .inner
                    })
                    .inner
            })
            .inner
    }

    fn page_contents(
        &mut self,
        ui: &mut Ui,
        now: DateTime<Utc>,
        focus_search: bool,
    ) -> Option<Action> {
        match &self.selection {
            Some(selection) => dashboard::show(
                ui,
                selection,
                self.units,
                &mut self.atlas,
                dashboard::WeatherView {
                    mode: self.data_mode,
                    source: self.daily_source,
                    station: station_weather(&self.weather, selection, self.data_mode),
                    now,
                    comparison_period: self.comparison_period,
                    overlays: self.history_overlays,
                },
            ),
            None => welcome::show(
                ui,
                &mut self.search,
                &mut self.atlas,
                self.data_mode,
                focus_search,
            ),
        }
    }

    /// Handles changes to the current page or settings; widgets handle their own input state.
    fn apply(&mut self, action: Action, now: DateTime<Utc>, ctx: &Context) {
        match action {
            Action::GoHome => self.change_page(None, ctx),
            Action::OpenPlace(place) => {
                if catalog::includes(self.data_mode, place) {
                    self.change_page(Some(Selection::open(place, now, self.data_mode)), ctx);
                }
            }
            Action::OpenDate(date) => {
                if let Some(selection) = &mut self.selection {
                    selection.set_date(date, self.data_mode);
                    self.daily_source = DailySource::Automatic;
                }
            }
            Action::SetDataMode(mode) => {
                self.set_data_mode(mode, ctx);
            }
            Action::SetDailySource(source) => self.daily_source = source,
            Action::SetComparisonPeriod(period) => self.comparison_period = period,
            Action::SetHistoryOverlay(overlay, enabled) => {
                self.history_overlays.set(overlay, enabled)
            }
            Action::SetUnits(units) => self.units = units,
            Action::SetTheme(theme) => theme::set_window_theme(ctx, theme),
            Action::ScrollToTop => self.scroll_to_top = true,
        }
        ctx.request_repaint();
    }

    fn set_data_mode(&mut self, mode: DataMode, ctx: &Context) {
        self.data_mode = mode;
        if self
            .selection
            .as_ref()
            .is_some_and(|selection| !catalog::includes(mode, selection.place()))
        {
            // Return to the city picker if this city isn't in the new mode's catalog.
            self.change_page(None, ctx);
        } else {
            if let Some(selection) = &mut self.selection {
                selection.update_history(mode);
            }
            self.daily_source = DailySource::Automatic;
            self.scroll_to_top = true;
        }
    }

    fn change_page(&mut self, selection: Option<Selection>, ctx: &Context) {
        match &selection {
            Some(city) => self.atlas.focus_on(city.place()),
            None => self.atlas.reset_view(),
        }
        self.selection = selection;
        self.daily_source = DailySource::Automatic;
        self.search.clear(ctx);
        self.scroll_to_top = true;
    }
}

fn station_weather<'a>(
    weather: &'a WeatherData,
    selection: &Selection,
    mode: DataMode,
) -> Option<StationWeather<'a>> {
    if mode == DataMode::Demo {
        return None;
    }
    Some(weather.station_weather(selection.place().station()?, selection.today()))
}

impl eframe::App for Alnomac {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.show(ctx, Utc::now());
    }

    fn clear_color(&self, visuals: &eframe::egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}
