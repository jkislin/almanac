//! The application: owns all state, runs one frame at a time and applies the actions screens return.

use crate::{
    action::Action,
    archive::Units,
    catalog::Place,
    dashboard,
    layout::{self, MAX_CONTENT_WIDTH},
    map::Atlas,
    masthead,
    search::PlaceSearch,
    selection::Selection,
    theme::{self, Palette},
    welcome,
};
use chrono::{DateTime, Utc};
use eframe::egui::{
    CentralPanel, Context, Frame, Key, Margin, Modifiers, ScrollArea, SystemTheme, Theme,
    ViewportCommand,
};
use std::time::Duration;

#[cfg(test)]
mod tests;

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
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // TEMP preview hook
        let mut app = Self::with_context(&cc.egui_ctx);
        cc.egui_ctx
            .all_styles_mut(|style| style.animation_time = 0.0);
        if let Ok(theme) = std::env::var("ALMANAC_THEME") {
            cc.egui_ctx.set_theme(if theme == "dark" {
                Theme::Dark
            } else {
                Theme::Light
            });
        }
        if let Ok(id) = std::env::var("ALMANAC_PREVIEW") {
            if let Some(place) = crate::catalog::PLACES.iter().find(|place| place.id == id) {
                app.apply(Action::OpenPlace(place), Utc::now(), &cc.egui_ctx);
            }
        }
        app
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
        // TEMP screenshot driver
        if let Ok(path) = std::env::var("ALMANAC_SHOT") {
            ctx.request_repaint();
            if ctx.cumulative_pass_nr() == 15 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let shot = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    eframe::egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(image) = shot {
                write_bmp(&path, &image);
                std::process::exit(0);
            }
        }
        if let Some(selection) = &mut self.selection {
            selection.refresh_today(now);
            // Keep Today's edition current even if the window is left idle.
            ctx.request_repaint_after(Duration::from_secs(30));
        }
        let focus_search = ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K));

        let masthead_action = masthead::show(
            ctx,
            &mut self.search,
            self.units,
            self.selection.is_some(),
            focus_search,
        );
        if let Some(action) = masthead_action {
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
        if let Some(offset) = std::env::var("ALMANAC_SCROLL")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let top_margin = if self.selection.is_some() { 10 } else { 18 };
        let page_color = Palette::of(&ctx.style().visuals).paper;
        CentralPanel::default()
            .frame(Frame::new().fill(page_color))
            .show(ctx, |ui| {
                scroll
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin {
                                left: 19,
                                right: 19,
                                top: top_margin,
                                bottom: 18,
                            })
                            .show(ui, |ui| {
                                layout::centered(ui, MAX_CONTENT_WIDTH, |ui| {
                                    match &self.selection {
                                        Some(selection) => dashboard::show(
                                            ui,
                                            selection,
                                            self.units,
                                            &mut self.atlas,
                                        ),
                                        None => welcome::show(
                                            ui,
                                            &mut self.search,
                                            &mut self.atlas,
                                            focus_search,
                                        ),
                                    }
                                })
                            })
                            .inner
                    })
                    .inner
            })
            .inner
    }

    /// The only place app state changes in response to the user.
    fn apply(&mut self, action: Action, now: DateTime<Utc>, ctx: &Context) {
        match action {
            Action::GoHome => self.go_home(ctx),
            Action::OpenPlace(place) => self.open_place(place, now, ctx),
            Action::OpenDate(date) => {
                if let Some(selection) = &mut self.selection {
                    selection.set_date(date);
                }
            }
            Action::SetUnits(units) => self.units = units,
            Action::SetTheme(theme) => {
                ctx.set_theme(theme);
                // Keep the window's own title bar in step with the page.
                ctx.send_viewport_cmd(ViewportCommand::SetTheme(match theme {
                    Theme::Light => SystemTheme::Light,
                    Theme::Dark => SystemTheme::Dark,
                }));
            }
            Action::ScrollToTop => self.scroll_to_top = true,
        }
        ctx.request_repaint();
    }

    fn open_place(&mut self, place: &'static Place, now: DateTime<Utc>, ctx: &Context) {
        if let Some(selection) = Selection::open(place, now) {
            self.selection = Some(selection);
            self.atlas.focus_on(place);
            self.search.clear(ctx);
            self.scroll_to_top = true;
        }
    }

    fn go_home(&mut self, ctx: &Context) {
        self.selection = None;
        self.atlas.reset_view();
        self.search.clear(ctx);
        self.scroll_to_top = true;
    }
}

impl eframe::App for Almanac {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.show(ctx, Utc::now());
    }

    fn clear_color(&self, visuals: &eframe::egui::Visuals) -> [f32; 4] {
        Palette::of(visuals).paper.to_normalized_gamma_f32()
    }
}

// TEMP: a dependency-free BMP writer for the screenshot driver.
fn write_bmp(path: &str, image: &eframe::egui::ColorImage) {
    let [w, h] = image.size;
    let row = w * 4;
    let size = 54 + row * h;
    let mut out = Vec::with_capacity(size);
    out.extend(b"BM");
    out.extend((size as u32).to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend((w as i32).to_le_bytes());
    out.extend((-(h as i32)).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(((row * h) as u32).to_le_bytes());
    out.extend([0u8; 16]);
    for p in &image.pixels {
        out.extend([p.b(), p.g(), p.r(), 255]);
    }
    std::fs::write(path, out).unwrap();
}
