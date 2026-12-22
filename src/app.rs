//! Application state and frame loop. Screens describe what the user clicked with an [`Action`].

use crate::{
    archive::Units,
    catalog::Place,
    dashboard,
    layout::{self, PAGE_SIDE_MARGIN},
    map::Atlas,
    masthead,
    search::PlaceSearch,
    selection::Selection,
    theme, welcome,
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
    SetUnits(Units),
    SetTheme(Theme),
    ScrollToTop,
}

/// The Weather Almanac desktop application.
pub struct Almanac {
    atlas: Atlas,
    search: PlaceSearch,
    /// The city being viewed; `None` on the start page.
    selection: Option<Selection>,
    units: Units,
    /// Set when the next frame should start with the page scrolled to the top.
    scroll_to_top: bool,
}

impl Almanac {
    /// Creates the app and installs its fonts and styles into the eframe context.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_context(&cc.egui_ctx)
    }

    fn with_context(ctx: &Context) -> Self {
        theme::install(ctx);
        Self {
            atlas: Atlas::new(),
            search: PlaceSearch::default(),
            selection: None,
            units: Units::default(),
            scroll_to_top: false,
        }
    }

    /// Runs one frame. The clock is passed in so tests can control it.
    fn show(&mut self, ctx: &Context, now: DateTime<Utc>) {
        if let Some(selection) = &mut self.selection {
            selection.refresh_today(now);
            // Keep Today's instance current even if the window is left idle.
            ctx.request_repaint_after(Duration::from_secs(30));
        }
        let focus_search = ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K));

        let city_units = self.selection.as_ref().map(|_| self.units);
        if let Some(action) = masthead::show(ctx, &mut self.search, city_units, focus_search) {
            self.apply(action, now, ctx);
        }
        if let Some(action) = self.show_page(ctx, focus_search) {
            self.apply(action, now, ctx);
        }
    }

    /// The scrolling area below the masthead: the city page, or the start page.
    fn show_page(&mut self, ctx: &Context, focus_search: bool) -> Option<Action> {
        let mut scroll = ScrollArea::vertical()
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
                scroll
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(page_margin)
                            .show(ui, |ui| {
                                layout::centered_page(ui, |ui| self.page_contents(ui, focus_search))
                            })
                            .inner
                    })
                    .inner
            })
            .inner
    }

    fn page_contents(&mut self, ui: &mut Ui, focus_search: bool) -> Option<Action> {
        match &self.selection {
            Some(selection) => dashboard::show(ui, selection, self.units, &mut self.atlas),
            None => welcome::show(ui, &mut self.search, &mut self.atlas, focus_search),
        }
    }

    /// Handles changes to the current page or settings; widgets handle their own input state.
    fn apply(&mut self, action: Action, now: DateTime<Utc>, ctx: &Context) {
        match action {
            Action::GoHome => self.change_page(None, ctx),
            Action::OpenPlace(place) => {
                if let Some(selection) = Selection::open(place, now) {
                    self.change_page(Some(selection), ctx);
                }
            }
            Action::OpenDate(date) => {
                if let Some(selection) = &mut self.selection {
                    selection.set_date(date);
                }
            }
            Action::SetUnits(units) => self.units = units,
            Action::SetTheme(theme) => theme::set_window_theme(ctx, theme),
            Action::ScrollToTop => self.scroll_to_top = true,
        }
        ctx.request_repaint();
    }

    fn change_page(&mut self, selection: Option<Selection>, ctx: &Context) {
        match &selection {
            Some(city) => self.atlas.focus_on(city.place()),
            None => self.atlas.reset_view(),
        }
        self.selection = selection;
        self.search.clear(ctx);
        self.scroll_to_top = true;
    }
}

impl eframe::App for Almanac {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.show(ctx, Utc::now());
    }

    fn clear_color(&self, visuals: &eframe::egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}
