//! Application state and frame loop. Screens describe what the user clicked with an [`Action`].

use crate::{
    archive::{BaselinePeriod, Resolution, Units},
    catalog::Place,
    dashboard,
    layout::{self, PAGE_SIDE_MARGIN},
    map::Atlas,
    masthead,
    search::PlaceSearch,
    selection::Selection,
    theme,
    weather_data::{DailySource, WeatherData},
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
    SetResolution(Resolution),
    SetDailySource(DailySource),
    SetComparisonPeriod(BaselinePeriod),
    SetChartLayer(dashboard::ChartLayer, bool),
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
    daily_source: DailySource,
    weather: WeatherData,
    units: Units,
    comparison_period: BaselinePeriod,
    chart_options: dashboard::ChartOptions,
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
            daily_source: DailySource::default(),
            weather,
            units: Units::default(),
            comparison_period: BaselinePeriod::default(),
            chart_options: dashboard::ChartOptions::default(),
            scroll_to_top: false,
        }
    }

    /// Runs one frame. The clock is passed in so tests can control it.
    fn show(&mut self, ctx: &Context, now: DateTime<Utc>) {
        let context = ctx.clone();
        self.weather
            .advance_older(move || context.request_repaint());
        if let Some(selection) = &mut self.selection {
            selection.refresh_today(now);
            // Keep the city's local date current even if the window is left idle.
            ctx.request_repaint_after(Duration::from_secs(30));
        }
        let focus_search = ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K));

        let city = self
            .selection
            .as_ref()
            .map(|selection| masthead::CityControls {
                units: self.units,
                availability: {
                    let station = self
                        .weather
                        .station_weather(&selection.place().station, selection.today());
                    match selection.resolution() {
                        Resolution::Day => station.availability(selection.date()),
                        _ => station.history_availability(),
                    }
                },
            });
        if let Some(action) = masthead::show(ctx, &mut self.search, city, focus_search) {
            self.apply(action, now, ctx);
        }
        if let Some(selection) = &mut self.selection {
            let context = ctx.clone();
            self.weather.refresh(
                selection.place(),
                (selection.resolution() == Resolution::Day).then_some(selection.date()),
                selection.today(),
                now,
                move || context.request_repaint(),
            );
            let station = self
                .weather
                .station_weather(&selection.place().station, selection.today());
            selection.set_first_date(station.first_date());
        }
        if let Some(action) = self.show_page(ctx, now, focus_search) {
            self.apply(action, now, ctx);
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
        match self.displayed_selection() {
            Some(selection) => dashboard::show(
                ui,
                &selection,
                self.units,
                &mut self.atlas,
                dashboard::WeatherView {
                    source: self.daily_source,
                    station: self
                        .weather
                        .station_weather(&selection.place().station, selection.today()),
                    now,
                    comparison_period: self.comparison_period,
                    chart_options: self.chart_options,
                },
            ),
            None => welcome::show(ui, &mut self.search, &mut self.atlas, focus_search),
        }
    }

    /// An unavailable month or season can display a fallback without changing the requested date.
    /// That lets a new observation restore the current period and keeps Day/Week on the same date.
    fn displayed_selection(&self) -> Option<Selection> {
        let mut selection = self.selection?;
        let resolution = selection.resolution();
        if resolution.requires_coverage_to_date() {
            let station = self
                .weather
                .station_weather(&selection.place().station, selection.today());
            if let Some(date) = station
                .covered_periods(resolution)
                .resolve(selection.date())
            {
                selection.set_date(date);
            }
        }
        Some(selection)
    }

    /// Handles changes to the current page or settings; widgets handle their own input state.
    fn apply(&mut self, action: Action, now: DateTime<Utc>, ctx: &Context) {
        match action {
            Action::GoHome => self.change_page(None, ctx),
            Action::OpenPlace(place) => {
                self.change_page(Some(Selection::open(place, now)), ctx);
            }
            Action::OpenDate(date) => {
                if let Some(selection) = &mut self.selection {
                    selection.set_date(date);
                    self.daily_source = DailySource::Automatic;
                }
            }
            Action::SetResolution(resolution) => {
                if let Some(selection) = &mut self.selection {
                    selection.set_resolution(resolution);
                    self.daily_source = DailySource::Automatic;
                    self.scroll_to_top = true;
                }
            }
            Action::SetDailySource(source) => self.daily_source = source,
            Action::SetComparisonPeriod(period) => {
                self.comparison_period = period;
                self.request_baseline_archive(period);
            }
            Action::SetChartLayer(layer, enabled) => {
                self.chart_options.set(layer, enabled);
                if let (dashboard::ChartLayer::Baseline(period), true) = (layer, enabled) {
                    self.request_baseline_archive(period);
                }
            }
            Action::SetUnits(units) => self.units = units,
            Action::SetTheme(theme) => theme::set_window_theme(ctx, theme),
            Action::ScrollToTop => self.scroll_to_top = true,
        }
        ctx.request_repaint();
    }

    /// Opt in for the current station only; retaining a preference while browsing is not a request.
    fn request_baseline_archive(&mut self, period: BaselinePeriod) {
        if let Some(selection) = self.selection.filter(|_| period.needs_older_archive()) {
            self.weather.request_older(&selection.place().station);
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

impl eframe::App for Alnomac {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.show(ctx, Utc::now());
    }

    fn clear_color(&self, visuals: &eframe::egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}
