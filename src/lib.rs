mod archive;
mod catalog;
mod dashboard;
mod map;
mod search;
mod theme;

use archive::{CalendarDay, DayHistory, Units};
use catalog::{Place, PLACES};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use eframe::egui::{
    vec2, Align, CentralPanel, Color32, Context, Frame, Key, Layout, Margin, Modifiers, ScrollArea,
    Sense, Stroke, TopBottomPanel, Ui,
};
use map::{MapView, WorldMap};
use search::PlaceSearch;
use std::time::Duration;
use theme::{Icon, CARD, DARK, GREEN, INK, LIGHT, LIGHT_MUTED, LINE, MUTED, PAPER};

const MAX_WIDTH: f32 = 1216.0;

pub struct Almanac {
    world: WorldMap,
    map_view: MapView,
    search: PlaceSearch,
    selection: Option<Selection>,
    units: Units,
    scroll_to_top: bool,
}

struct Selection {
    place: &'static Place,
    date: NaiveDate,
    today: NaiveDate,
    history: DayHistory,
}

impl Selection {
    fn new(place: &'static Place, now: DateTime<Utc>) -> Option<Self> {
        let today = place.local_day(now);
        let history = DayHistory::new(place, today.into(), today)?;
        Some(Self {
            place,
            date: today,
            today,
            history,
        })
    }

    fn refresh_today(&mut self, now: DateTime<Utc>) {
        let today = self.place.local_day(now);
        if today != self.today {
            let date = if self.date == self.today {
                Some(today)
            } else {
                CalendarDay::from(self.date).resolve(self.date.year(), today)
            };
            if let Some(date) = date {
                if let Some(history) = DayHistory::new(self.place, date.into(), today) {
                    self.history = history;
                    self.date = date;
                    self.today = today;
                }
            }
        }
    }

    fn set_date(&mut self, date: NaiveDate) {
        if date > self.today || date.year() < archive::FIRST_YEAR || self.date == date {
            return;
        }
        if CalendarDay::from(self.date) != CalendarDay::from(date) {
            if let Some(history) = DayHistory::new(self.place, date.into(), self.today) {
                self.history = history;
            } else {
                return;
            }
        }
        self.date = date;
    }
}

impl Almanac {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_context(&cc.egui_ctx)
    }

    fn with_context(ctx: &Context) -> Self {
        theme::install(ctx);
        Self {
            world: WorldMap::load(),
            map_view: MapView::default(),
            search: PlaceSearch::default(),
            selection: None,
            units: Units::default(),
            scroll_to_top: false,
        }
    }

    fn open_place(&mut self, place: &'static Place, now: DateTime<Utc>, ctx: &Context) {
        if let Some(selection) = Selection::new(place, now) {
            self.selection = Some(selection);
            self.map_view.focus(place);
            self.search.clear(ctx);
            self.scroll_to_top = true;
            ctx.request_repaint();
        }
    }

    fn apply(&mut self, action: Action, now: DateTime<Utc>, ctx: &Context) {
        match action {
            Action::Home => {
                self.selection = None;
                self.map_view = MapView::default();
                self.search.clear(ctx);
                self.scroll_to_top = true;
                ctx.request_repaint();
            }
            Action::Place(place) => self.open_place(place, now, ctx),
            Action::Date(date) => {
                if let Some(selection) = &mut self.selection {
                    selection.set_date(date);
                    ctx.request_repaint();
                }
            }
        }
    }

    fn top_bar(&mut self, ctx: &Context, focus_search: bool) -> Option<Action> {
        let selected = self.selection.is_some();
        let wide = ctx.screen_rect().width() >= 720.0;
        TopBottomPanel::top("masthead")
            .exact_height(if selected && !wide { 98.0 } else { 54.0 })
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0, LINE))
                    .inner_margin(Margin::symmetric(19, 8)),
            )
            .show(ctx, |ui| {
                theme::centered(ui, MAX_WIDTH, |ui| {
                    let mut choice = None;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (mark, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                        theme::brand_mark(ui.painter(), mark);
                        ui.label(theme::text("Weather Almanac", theme::display(23.0), INK));
                        if selected && theme::chip(ui, "Home", false)
                            .on_hover_text("Return to the start page").clicked()
                        {
                            choice = Some(Action::Home);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if selected {
                                for (unit, label) in
                                    [(Units::Metric, "°C"), (Units::Imperial, "°F")]
                                {
                                    if theme::chip(ui, label, self.units == unit)
                                        .on_hover_text(if unit == Units::Metric {
                                            "Celsius and millimeters"
                                        } else {
                                            "Fahrenheit and inches"
                                        })
                                        .clicked()
                                    {
                                        self.units = unit;
                                    }
                                }
                            }
                            if wide || !selected {
                                demo_badge(ui);
                            }
                            if selected && wide {
                                let field_width = ui.available_width().min(340.0);
                                if let Some(place) = self.search.show(ui, field_width, 36.0, focus_search) {
                                    choice = Some(Action::Place(place));
                                }
                            }
                        });
                    });
                    if selected && !wide {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if let Some(place) = self.search.show(
                                ui,
                                ui.available_width() - 137.0,
                                36.0,
                                focus_search,
                            ) {
                                choice = Some(Action::Place(place));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), demo_badge);
                        });
                    }
                    choice
                })
            })
            .inner
    }

    fn welcome(&mut self, ui: &mut Ui, focus_search: bool) -> Option<&'static Place> {
        let wide = ui.available_width() >= 890.0;
        let choose = if wide {
            theme::columns(ui, &[0.465, 0.535], 16.0, |cols| {
                let search_choice = self.welcome_intro(&mut cols[0], focus_search, true);
                let map_choice =
                    map_card(&mut cols[1], &self.world, &mut self.map_view, None, 316.0);
                search_choice.or(map_choice)
            })
        } else {
            let search_choice = self.welcome_intro(ui, focus_search, false);
            ui.add_space(12.0);
            let map_choice = map_card(ui, &self.world, &mut self.map_view, None, 245.0);
            search_choice.or(map_choice)
        };
        ui.add_space(19.0);
        ui.label(theme::kicker("INSIDE THE ALMANAC", GREEN));
        ui.add_space(2.0);
        let features = [
            ("01", Icon::Up, "The records", "See the hottest, coldest, and wettest editions of the day, and the years that set them."),
            ("02", Icon::Calendar, "What’s typical", "Compare the daily high, low, and precipitation with the same day’s historical averages."),
            ("03", Icon::Clock, "This day in other years", "Jump to last year, a decade ago, or any available year without changing the calendar day."),
        ];
        if ui.available_width() >= 700.0 {
            theme::columns(ui, &[1.0 / 3.0; 3], 12.0, |cols| {
                for (col, (n, icon, heading, detail)) in cols.iter_mut().zip(features) {
                    feature_card(col, n, icon, heading, detail);
                }
            });
        } else {
            for (n, icon, heading, detail) in features {
                feature_card(ui, n, icon, heading, detail);
                ui.add_space(5.0);
            }
        }
        ui.add_space(10.0);
        ui.label(theme::text(
            "Prototype only. All weather readings, averages, and records are simulated.",
            theme::sans(11.5),
            MUTED,
        ));
        choose
    }

    fn welcome_intro(
        &mut self,
        ui: &mut Ui,
        focus_search: bool,
        wide: bool,
    ) -> Option<&'static Place> {
        let width = ui.available_width();
        let pad = if width > 455.0 { 28 } else { 19 };
        Frame::new().fill(DARK).corner_radius(13).inner_margin(Margin::same(pad)).show(ui, |ui| {
            ui.set_width(width - 2.0 * f32::from(pad));
            if wide {
                ui.set_min_height(457.0 - 2.0 * f32::from(pad));
            }
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 15.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.1, Color32::from_rgb(237, 195, 130));
                ui.label(theme::kicker("THE DAILY WEATHER ARCHIVE", LIGHT_MUTED));
            });
            ui.add_space(10.0);
            ui.label(theme::text("Weather has\na memory.", theme::display(if width > 490.0 { 65.0 } else { 53.0 }), LIGHT));
            ui.add_space(6.0);
            ui.label(theme::text("Look up a place to see what’s typical for the day, how far it’s strayed, and what happened on this date in years past.", theme::sans(15.0), LIGHT_MUTED));
            ui.add_space(18.0);
            ui.label(theme::kicker("START WITH A LOCATION", LIGHT));
            let field_width = ui.available_width();
            let mut choice = self.search.show(ui, field_width, 47.0, focus_search);
            ui.add_space(7.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::text("Try", theme::strong(12.0), LIGHT_MUTED));
                for place in &PLACES[..5] {
                    if theme::chip(ui, place.city, false).clicked() {
                        choice = Some(place);
                    }
                }
            });
            choice
        }).inner
    }

    fn dashboard(&mut self, ui: &mut Ui) -> Option<Action> {
        let selection = self.selection.as_ref()?;
        let history = &selection.history;
        let today = selection.today;
        let place = selection.place;
        let date = selection.date;
        let edition = history.in_year(date.year())?;

        location_title(ui, place, date, today);
        ui.add_space(4.0);
        let date_choice = dashboard::date_bar(ui, date, today, history);
        ui.add_space(8.0);
        let record_choice = dashboard::records(ui, history, edition, self.units);
        ui.add_space(10.0);

        let (map_choice, comparison_choice) = if ui.available_width() >= 892.0 {
            theme::columns(ui, &[0.623, 0.377], 14.0, |cols| {
                dashboard::reading(&mut cols[0], edition, today, history, self.units);
                cols[0].add_space(12.0);
                let comparison = dashboard::comparisons(&mut cols[0], edition, history, self.units);
                let map = map_card(
                    &mut cols[1],
                    &self.world,
                    &mut self.map_view,
                    Some(place),
                    214.0,
                );
                cols[1].add_space(9.0);
                dashboard::method_note(&mut cols[1]);
                (map, comparison)
            })
        } else {
            dashboard::reading(ui, edition, today, history, self.units);
            ui.add_space(12.0);
            let comparison = dashboard::comparisons(ui, edition, history, self.units);
            ui.add_space(12.0);
            let map = map_card(ui, &self.world, &mut self.map_view, Some(place), 230.0);
            ui.add_space(9.0);
            dashboard::method_note(ui);
            (map, comparison)
        };
        date_choice
            .or(record_choice)
            .or(comparison_choice)
            .map(Action::Date)
            .or_else(|| {
                map_choice
                    .filter(|other| other.id != place.id)
                    .map(Action::Place)
            })
    }
}

enum Action {
    Home,
    Place(&'static Place),
    Date(NaiveDate),
}

impl eframe::App for Almanac {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.show(ctx, Utc::now());
    }

    fn clear_color(&self, _visuals: &eframe::egui::Visuals) -> [f32; 4] {
        PAPER.to_normalized_gamma_f32()
    }
}

impl Almanac {
    fn show(&mut self, ctx: &Context, now: DateTime<Utc>) {
        if let Some(selection) = &mut self.selection {
            selection.refresh_today(now);
            // Keep Today's edition current even if the window is left idle.
            ctx.request_repaint_after(Duration::from_secs(30));
        }
        let focus_search = ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K));
        if let Some(action) = self.top_bar(ctx, focus_search) {
            self.apply(action, now, ctx);
        }
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll_to_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }

        let action = CentralPanel::default()
            .frame(Frame::new().fill(PAPER))
            .show(ctx, |ui| {
                scroll
                    .show(ui, |ui| {
                        let top = if self.selection.is_some() { 10 } else { 18 };
                        Frame::new()
                            .inner_margin(Margin {
                                left: 19,
                                right: 19,
                                top,
                                bottom: 18,
                            })
                            .show(ui, |ui| {
                                theme::centered(ui, MAX_WIDTH, |ui| {
                                    if self.selection.is_some() {
                                        self.dashboard(ui)
                                    } else {
                                        self.welcome(ui, focus_search).map(Action::Place)
                                    }
                                })
                            })
                            .inner
                    })
                    .inner
            })
            .inner;

        if let Some(action) = action {
            self.apply(action, now, ctx);
        }
    }
}

fn demo_badge(ui: &mut Ui) {
    theme::badge(ui, theme::kicker("SIMULATED DATA", GREEN), theme::MINT);
}

fn location_title(ui: &mut Ui, place: &Place, date: NaiveDate, today: NaiveDate) {
    let width = ui.available_width();
    let city = |ui: &mut Ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 19.0;
            let (pin, _) = ui.allocate_exact_size(vec2(17.0, 17.0), Sense::hover());
            Icon::Pin.paint(ui.painter(), pin.center(), 17.0, GREEN);
            ui.label(theme::kicker(place.area().to_uppercase(), GREEN));
        });
        ui.label(theme::text(
            place.city,
            theme::display(if width > 650.0 { 43.0 } else { 38.0 }),
            INK,
        ));
    };
    let current = |ui: &mut Ui| {
        ui.label(theme::text(
            date.format("%B %-d, %Y").to_string(),
            theme::display(24.0),
            INK,
        ));
        ui.label(theme::text(
            if date == today {
                "Today at this location".to_owned()
            } else {
                format!("{} edition", date.format("%A"))
            },
            theme::sans(12.0),
            MUTED,
        ));
    };
    if width >= 680.0 {
        theme::columns(ui, &[0.65, 0.35], 10.0, |cols| {
            city(&mut cols[0]);
            cols[1].add_space(12.0);
            cols[1].with_layout(Layout::top_down(Align::Max), current);
        });
    } else {
        city(ui);
        current(ui);
    }
}

fn map_card(
    ui: &mut Ui,
    world: &WorldMap,
    view: &mut MapView,
    selected: Option<&Place>,
    height: f32,
) -> Option<&'static Place> {
    let width = ui.available_width();
    theme::card()
        .show(ui, |ui| {
            ui.set_width(width - 2.0);
            let margin = if selected.is_some() { 12 } else { 15 };
            Frame::new()
                .inner_margin(Margin::symmetric(margin, 9))
                .show(ui, |ui| {
                    ui.set_width(width - 2.0 - 2.0 * f32::from(margin));
                    ui.horizontal(|ui| {
                        ui.label(theme::kicker("LOCATION ATLAS", GREEN));
                        if selected.is_none() {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                theme::badge(
                                    ui,
                                    theme::kicker(format!("{} DEMO CITIES", PLACES.len()), GREEN),
                                    theme::MINT,
                                );
                            });
                        }
                    });
                    ui.label(theme::text(
                        selected.map_or("Explore the map", |place| place.city),
                        theme::display(27.0),
                        INK,
                    ));
                    if let Some(place) = selected {
                        ui.label(theme::text(
                            map::coordinates(place),
                            theme::sans(12.0),
                            MUTED,
                        ));
                    }
                });
            let pick = view.show(ui, world, height, selected);
            Frame::new()
                .inner_margin(Margin::symmetric(margin, 7))
                .show(ui, |ui| {
                    ui.label(theme::text(
                        "Drag to pan · + / − to zoom · Select a dot to open",
                        theme::sans(11.0),
                        MUTED,
                    ));
                    ui.label(theme::text(
                        "Basemap: Natural Earth",
                        theme::sans(10.5),
                        MUTED,
                    ));
                });
            pick
        })
        .inner
}

fn feature_card(ui: &mut Ui, number: &str, icon: Icon, heading: &str, detail: &str) {
    let width = ui.available_width();
    theme::card()
        .inner_margin(Margin::symmetric(13, 10))
        .show(ui, |ui| {
            ui.set_width(width - 28.0);
            ui.set_min_height(96.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(23.0, 23.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 11.0, theme::MINT);
                icon.paint(ui.painter(), rect.center(), 14.0, GREEN);
                ui.label(theme::kicker(number, GREEN));
            });
            ui.label(theme::text(heading, theme::display(22.0), INK));
            ui.label(theme::text(detail, theme::sans(12.0), MUTED));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use eframe::egui::{self, Event, FullOutput, PointerButton, Pos2, RawInput, Rect, Shape};

    struct UiTest {
        app: Almanac,
        ctx: Context,
        size: egui::Vec2,
        now: DateTime<Utc>,
        output: FullOutput,
    }

    impl UiTest {
        fn new(width: f32, height: f32) -> Self {
            let ctx = Context::default();
            let mut test = Self {
                app: Almanac::with_context(&ctx),
                ctx,
                size: vec2(width, height),
                now: Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap(),
                output: FullOutput::default(),
            };
            test.frame(vec![], Modifiers::NONE);
            test.frame(vec![], Modifiers::NONE);
            test
        }

        fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
            self.output = self.ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                    events,
                    modifiers,
                    ..RawInput::default()
                },
                |ctx| self.app.show(ctx, self.now),
            );
        }

        fn find(&self, label: &str) -> Option<Pos2> {
            self.output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.job.text == label => {
                        let bounds = text.visual_bounding_rect();
                        shape
                            .clip_rect
                            .contains(bounds.center())
                            .then(|| bounds.center())
                    }
                    _ => None,
                })
        }

        fn click(&mut self, label: &str) {
            let pos = self
                .find(label)
                .unwrap_or_else(|| panic!("missing visible {label:?}"));
            self.click_at(pos);
        }

        fn click_at(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
            for pressed in [true, false] {
                self.frame(
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                    Modifiers::NONE,
                );
            }
            self.frame(vec![], Modifiers::NONE);
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            for pressed in [true, false] {
                self.frame(
                    vec![Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    }],
                    modifiers,
                );
            }
        }

        fn selected(&self) -> &Selection {
            self.app.selection.as_ref().unwrap()
        }
    }

    #[test]
    fn gui_searches_from_the_masthead_and_jumps_to_the_same_day() {
        let mut ui = UiTest::new(1280.0, 810.0);
        assert!(ui.find("Weather Almanac").is_some());
        assert!(ui.find("Explore the map").is_some());
        assert!(ui.app.selection.is_none());
        ui.click("Seattle");
        assert_eq!(ui.selected().place.id, "sea");
        assert_eq!(ui.selected().date, ui.selected().today);
        assert!(ui.find("The record book").is_some());
        assert!(ui.find("10 years earlier").is_some());
        ui.click("10 years ago");
        assert_eq!(
            ui.selected().date,
            NaiveDate::from_ymd_opt(2016, 8, 16).unwrap()
        );
        ui.click("Last year");
        assert_eq!(
            ui.selected().date,
            NaiveDate::from_ymd_opt(2025, 8, 16).unwrap()
        );
        ui.click("Today");
        assert_eq!(ui.selected().date, ui.selected().today);
        ui.click("2026");
        ui.click("1980");
        assert_eq!(
            ui.selected().date,
            NaiveDate::from_ymd_opt(1980, 8, 16).unwrap()
        );

        ui.key(Key::K, Modifiers::COMMAND);
        ui.frame(vec![Event::Text("Portland".to_owned())], Modifiers::NONE);
        assert!(ui.find("Portland, Maine, United States").is_some());
        ui.key(Key::ArrowDown, Modifiers::NONE);
        ui.key(Key::Enter, Modifiers::NONE);
        assert_eq!(ui.selected().place.id, "pwm");
        assert_eq!(ui.selected().date, ui.selected().today);
    }

    #[test]
    fn calendar_picker_and_year_arrows_keep_february_29() {
        let mut ui = UiTest::new(1280.0, 810.0);
        ui.click("Seattle");
        ui.click("Aug");
        ui.click("Feb");
        ui.click("16");
        ui.click("29");
        assert_eq!(
            ui.selected().date,
            NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()
        );
        ui.click("Last year");
        assert_eq!(ui.selected().date.year(), 2024);
        ui.click("‹");
        assert_eq!(
            ui.selected().date,
            NaiveDate::from_ymd_opt(2020, 2, 29).unwrap()
        );
        ui.click("›");
        assert_eq!(ui.selected().date.year(), 2024);
        ui.click("2024");
        ui.click("2016");
        assert_eq!(
            ui.selected().date,
            NaiveDate::from_ymd_opt(2016, 2, 29).unwrap()
        );
    }

    #[test]
    fn map_pins_open_their_city_on_the_local_day() {
        let mut ui = UiTest::new(1280.0, 810.0);
        // Auckland's pin is the easternmost in the default world view.
        let at = ui
            .output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Circle(circle) if (circle.radius - 3.1).abs() < 0.01 => Some(circle.center),
                _ => None,
            })
            .max_by(|a, b| a.x.total_cmp(&b.x));
        ui.click_at(at.expect("Auckland pin"));
        assert_eq!(ui.selected().place.id, "akl");
        assert_eq!(
            ui.selected().date,
            NaiveDate::from_ymd_opt(2026, 8, 17).unwrap()
        );
    }

    #[test]
    fn masthead_stays_visible_when_the_window_is_narrow() {
        let mut ui = UiTest::new(440.0, 560.0);
        ui.key(Key::K, Modifiers::COMMAND);
        let found = ui.find("New York, New York, United States");
        assert!(found.is_some());
        ui.key(Key::Enter, Modifiers::NONE);
        assert!(ui.find("Weather Almanac").is_some());
        assert!(ui.find("Search a demo city…").is_some());
        assert!(ui.find("SIMULATED DATA").is_some());
        assert!(ui.find("Weather Almanac").unwrap().y < 57.0);
    }

    #[test]
    fn opening_a_city_starts_on_its_today_then_year_navigation_is_independent() {
        let now = Utc.with_ymd_and_hms(2026, 8, 17, 2, 0, 0).unwrap();
        let mut seattle = Selection::new(&PLACES[1], now).unwrap();
        assert_eq!(seattle.date, NaiveDate::from_ymd_opt(2026, 8, 16).unwrap());
        let archive_date = NaiveDate::from_ymd_opt(2016, 8, 16).unwrap();
        seattle.set_date(archive_date);
        assert_eq!(seattle.date, archive_date);
        seattle.refresh_today(now + chrono::Duration::days(1));
        assert_eq!(seattle.date, archive_date);
        let tokyo = Selection::new(&PLACES[4], now).unwrap();
        assert_eq!(tokyo.date, NaiveDate::from_ymd_opt(2026, 8, 17).unwrap());
    }

    #[test]
    fn today_follows_local_midnight_without_changing_historical_selections() {
        let now = Utc.with_ymd_and_hms(2026, 12, 31, 23, 59, 0).unwrap();
        let place = catalog::search("London")[0];
        let mut selection = Selection::new(place, now).unwrap();
        selection.refresh_today(now + chrono::Duration::minutes(2));
        assert_eq!(selection.date, NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert_eq!(selection.history.editions[0].date, selection.date);
        assert_eq!(
            selection.history.editions.last().unwrap().date,
            NaiveDate::from_ymd_opt(archive::FIRST_YEAR, 1, 1).unwrap()
        );
    }
}
