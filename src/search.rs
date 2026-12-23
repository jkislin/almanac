//! The city search box: a text field with a dropdown of matching cities.

use crate::{
    archive::DataMode,
    catalog::{self, Place},
    icons::Icon,
    theme,
};
use eframe::egui::{
    popup::{popup_above_or_below_widget, PopupCloseBehavior},
    vec2, AboveOrBelow, Align, Button, Context, Id, Key, Layout, Margin, Modifiers, Rect, Response,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType,
};

/// Space at the sides of the text field for the magnifier and clear buttons.
const ICON_WIDTH: f32 = 36.0;
const CLEAR_BUTTON_ROOM: f32 = 30.0;
const RESULT_ROW_HEIGHT: f32 = 30.0;

/// Input shared by the welcome page's and masthead's city search boxes.
#[derive(Default)]
pub(crate) struct PlaceSearch {
    query: String,
    /// The row of the results list that the arrow keys have selected.
    highlighted: usize,
    matches: SearchResults,
}

#[derive(Default)]
struct SearchResults {
    query: String,
    mode: Option<DataMode>,
    places: Vec<&'static Place>,
}

/// What the text field and its buttons reported this frame.
struct SearchField {
    response: Response,
    open_results: bool,
}

/// The keys the search box reacts to.
#[derive(Default)]
struct SearchKeys {
    /// Rows to move the highlight: -1 for the up arrow, +1 for down.
    move_highlight: isize,
    submit: bool,
    cancel: bool,
}

fn field_id() -> Id {
    Id::new("city-search")
}

impl SearchKeys {
    fn read(ui: &mut Ui) -> Self {
        ui.input_mut(|input| {
            let up = input.consume_key(Modifiers::NONE, Key::ArrowUp);
            let down = input.consume_key(Modifiers::NONE, Key::ArrowDown);
            Self {
                move_highlight: isize::from(down) - isize::from(up),
                submit: input.consume_key(Modifiers::NONE, Key::Enter),
                cancel: input.consume_key(Modifiers::NONE, Key::Escape),
            }
        })
    }
}

impl PlaceSearch {
    /// Empties the box and closes the results.
    pub(crate) fn clear(&mut self, ctx: &Context) {
        *self = Self::default();
        ctx.memory_mut(|mem| {
            mem.surrender_focus(field_id());
            mem.close_popup();
        });
    }

    /// Shows the box. `focus` moves the keyboard focus into it. Returns the city the user chose.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        size: Vec2,
        mode: DataMode,
        focus: bool,
    ) -> Option<&'static Place> {
        let id = field_id();
        let popup_id = id.with("results");
        let colors = theme::colors(ui);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        if focus {
            ui.scroll_to_rect(rect, None);
            ui.memory_mut(|mem| mem.request_focus(id));
        }
        let (focused, popup_was_open) =
            ui.memory(|mem| (focus || mem.has_focus(id), mem.is_popup_open(popup_id)));
        // Consume arrows and Enter before the text edit handles keyboard input.
        let keys = if focused {
            SearchKeys::read(ui)
        } else {
            SearchKeys::default()
        };

        ui.painter().rect(
            rect,
            8,
            colors.card,
            Stroke::new(
                1.0_f32,
                if focused || popup_was_open {
                    colors.green
                } else {
                    colors.line
                },
            ),
            StrokeKind::Inside,
        );
        let field = self.show_field(ui, rect);

        if keys.cancel {
            ui.memory_mut(|mem| mem.close_popup());
            field.response.surrender_focus();
            return None;
        }
        if focus || field.open_results || keys.move_highlight != 0 {
            ui.memory_mut(|mem| mem.open_popup(popup_id));
        }
        let results_open = ui.memory(|mem| mem.is_popup_open(popup_id));
        if !ui.is_rect_visible(rect) || (!results_open && !keys.submit) {
            return None;
        }

        self.matches.update(&self.query, mode);
        let matches = &self.matches.places;
        self.highlighted = self
            .highlighted
            .saturating_add_signed(keys.move_highlight)
            .min(matches.len().saturating_sub(1));
        if keys.submit {
            if let Some(&place) = matches.get(self.highlighted) {
                return Some(place);
            }
        }
        let anchor = field.response.with_new_rect(rect);
        self.matches
            .show(ui, &anchor, self.highlighted, keys.move_highlight != 0)
    }

    /// The magnifier, the text edit and the clear button, drawn inside `rect`.
    fn show_field(&mut self, ui: &mut Ui, rect: Rect) -> SearchField {
        let id = field_id();
        let colors = theme::colors(ui);
        let magnifier_rect = Rect::from_min_size(rect.min, vec2(ICON_WIDTH, rect.height()));
        let magnifier = ui.interact(magnifier_rect, id.with("icon"), Sense::click());
        magnifier
            .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Focus city search"));
        Icon::Search.paint(ui.painter(), magnifier_rect.center(), 21.0, colors.muted);

        let input_rect = Rect::from_min_max(
            rect.min + vec2(ICON_WIDTH, 2.0),
            rect.max - vec2(CLEAR_BUTTON_ROOM, 2.0),
        );
        let mut input_ui = ui.new_child(
            UiBuilder::new()
                .id_salt("search-field")
                .max_rect(input_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        let text = input_ui.add(
            TextEdit::singleline(&mut self.query)
                .id(id)
                .frame(false)
                .margin(Margin::ZERO)
                .font(theme::sans(14.0))
                .hint_text(theme::text("Find a city…", theme::sans(14.0), colors.muted))
                .desired_width(input_rect.width())
                .min_size(input_rect.size())
                .vertical_align(Align::Center)
                .char_limit(100)
                .return_key(None),
        );

        let cleared = !self.query.is_empty() && clear_button(ui, rect);
        if cleared {
            self.query.clear();
        }
        let button_clicked = cleared || magnifier.clicked();
        if button_clicked {
            text.request_focus();
        }
        if text.changed() || cleared {
            self.highlighted = 0;
        }
        SearchField {
            open_results: button_clicked || text.changed() || text.clicked() || text.gained_focus(),
            response: text,
        }
    }
}

impl SearchResults {
    fn update(&mut self, query: &str, mode: DataMode) {
        if self.query != query || self.mode != Some(mode) {
            self.query.clear();
            self.query.push_str(query);
            self.mode = Some(mode);
            self.places = catalog::search(query, mode);
        }
    }

    /// The dropdown under (or, near the bottom of the window, above) the field.
    fn show(
        &self,
        ui: &mut Ui,
        anchor: &Response,
        highlighted: usize,
        scroll_to_highlight: bool,
    ) -> Option<&'static Place> {
        let screen = ui.ctx().screen_rect();
        let above = anchor.rect.top() - screen.top();
        let below = screen.bottom() - anchor.rect.bottom();
        let side = if below < 260.0 && above > below {
            AboveOrBelow::Above
        } else {
            AboveOrBelow::Below
        };
        let list_height = (above.max(below) - 41.0).clamp(68.0, 225.0);
        popup_above_or_below_widget(
            ui,
            anchor.id.with("results"),
            anchor,
            side,
            PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                let colors = theme::colors(ui);
                if self.places.is_empty() {
                    ui.label(theme::text(
                        "No city matches that search.",
                        theme::strong(13.0),
                        colors.ink,
                    ));
                    ui.label(theme::text(
                        if self.mode == Some(DataMode::Real) {
                            "Choose Demo data to search the full city list."
                        } else {
                            "Try a city, region, or country."
                        },
                        theme::sans(12.0),
                        colors.muted,
                    ));
                    return None;
                }
                let heading = if self.query.trim().is_empty() {
                    "LOCATIONS"
                } else {
                    "MATCHING LOCATIONS"
                };
                ui.label(theme::kicker(heading, colors.muted));
                self.show_match_list(ui, list_height, highlighted, scroll_to_highlight)
            },
        )
        .flatten()
    }

    fn show_match_list(
        &self,
        ui: &mut Ui,
        max_height: f32,
        highlighted: usize,
        scroll_to_highlight: bool,
    ) -> Option<&'static Place> {
        ScrollArea::vertical()
            .max_height(max_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let colors = theme::colors(ui);
                let mut choice = None;
                for (index, &place) in self.places.iter().enumerate() {
                    let label = if place.city == place.country {
                        place.city.to_owned()
                    } else {
                        place.qualified_name()
                    };
                    let button = Button::new(theme::text(label, theme::sans(13.0), colors.ink))
                        .selected(index == highlighted)
                        .corner_radius(6)
                        .truncate();
                    let row = ui.add_sized([ui.available_width(), RESULT_ROW_HEIGHT], button);
                    if index == highlighted && scroll_to_highlight {
                        row.scroll_to_me(Some(Align::Center));
                    }
                    if row.clicked() {
                        choice = Some(place);
                    }
                }
                choice
            })
            .inner
    }
}

/// The "×" inside the field's right edge; returns whether it was clicked.
fn clear_button(ui: &mut Ui, field_rect: Rect) -> bool {
    let colors = theme::colors(ui);
    let rect = Rect::from_center_size(
        field_rect.right_center() - vec2(15.0, 0.0),
        vec2(26.0, 26.0),
    );
    let response = ui.interact(rect, field_id().with("clear"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Clear city search"));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 5, colors.mint);
    }
    Icon::Close.paint(ui.painter(), rect.center(), 17.0, colors.muted);
    response.on_hover_text("Clear search").clicked()
}
