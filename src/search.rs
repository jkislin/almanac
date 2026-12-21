use crate::{
    catalog::{self, Place},
    theme::{self, Icon, CARD, GREEN, INK, LINE, MUTED},
};
use eframe::egui::{
    self, vec2, AboveOrBelow, Align, Button, Id, Key, Layout, Margin, Modifiers, Rect, ScrollArea,
    Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, WidgetInfo, WidgetType,
};

#[derive(Default)]
pub struct PlaceSearch {
    query: String,
    active: usize,
}

impl PlaceSearch {
    pub fn clear(&mut self, ctx: &egui::Context) {
        *self = Self::default();
        ctx.memory_mut(|mem| {
            mem.surrender_focus(Id::new("city-search"));
            mem.close_popup();
        });
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        width: f32,
        height: f32,
        focus: bool,
    ) -> Option<&'static Place> {
        let id = Id::new("city-search");
        let popup_id = id.with("results");
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        if focus {
            ui.scroll_to_rect(rect, None);
        }
        let focused = focus || ui.memory(|mem| mem.has_focus(id));
        let open = ui.memory(|mem| mem.is_popup_open(popup_id));
        if focus {
            ui.memory_mut(|mem| mem.request_focus(id));
        }

        let (step, submit, escape) = if focused {
            ui.input_mut(|input| {
                let up = input.consume_key(Modifiers::NONE, Key::ArrowUp);
                let down = input.consume_key(Modifiers::NONE, Key::ArrowDown);
                let enter = input.consume_key(Modifiers::NONE, Key::Enter);
                let escape = input.consume_key(Modifiers::NONE, Key::Escape);
                (isize::from(down) - isize::from(up), enter, escape)
            })
        } else {
            (0, false, false)
        };

        ui.painter().rect(
            rect,
            8,
            CARD,
            Stroke::new(1.0, if focused || open { GREEN } else { LINE }),
            StrokeKind::Inside,
        );
        let icon_rect = Rect::from_min_size(rect.min, vec2(36.0, rect.height()));
        let search_icon = ui.interact(icon_rect, id.with("icon"), Sense::click());
        search_icon
            .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Focus city search"));
        Icon::Search.paint(ui.painter(), icon_rect.center(), 21.0, MUTED);
        let input_rect = Rect::from_min_max(rect.min + vec2(36.0, 2.0), rect.max - vec2(30.0, 2.0));
        let mut input_ui = ui.new_child(
            UiBuilder::new()
                .id_salt("search-field")
                .max_rect(input_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        let response = input_ui.add(
            TextEdit::singleline(&mut self.query)
                .id(id)
                .frame(false)
                .margin(Margin::ZERO)
                .font(theme::sans(14.0))
                .hint_text(theme::text("Search a demo city…", theme::sans(14.0), MUTED))
                .desired_width(input_rect.width())
                .min_size(input_rect.size())
                .vertical_align(Align::Center)
                .char_limit(100)
                .return_key(None),
        );

        let clear_rect =
            Rect::from_center_size(rect.right_center() - vec2(15.0, 0.0), vec2(26.0, 26.0));
        let clear_clicked = if self.query.is_empty() {
            false
        } else {
            let clear = ui.interact(clear_rect, id.with("clear"), Sense::click());
            clear
                .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Clear city search"));
            if clear.hovered() || clear.has_focus() {
                ui.painter().rect_filled(clear_rect, 5, theme::MINT);
            }
            Icon::Close.paint(ui.painter(), clear_rect.center(), 17.0, MUTED);
            clear.on_hover_text("Clear search").clicked()
        };
        if clear_clicked {
            self.query.clear();
            response.request_focus();
        }
        if search_icon.clicked() {
            response.request_focus();
        }
        if response.changed() || clear_clicked {
            self.active = 0;
        }
        if escape {
            ui.memory_mut(|mem| mem.close_popup());
            response.surrender_focus();
            return None;
        }
        if focus
            || clear_clicked
            || search_icon.clicked()
            || response.changed()
            || response.clicked()
            || response.gained_focus()
            || step != 0
        {
            ui.memory_mut(|mem| mem.open_popup(popup_id));
        }
        if !ui.is_rect_visible(rect) || (!ui.memory(|mem| mem.is_popup_open(popup_id)) && !submit) {
            return None;
        }

        let matches = catalog::search(&self.query);
        self.active = self
            .active
            .saturating_add_signed(step)
            .min(matches.len().saturating_sub(1));
        if submit {
            if let Some(&place) = matches.get(self.active) {
                return Some(place);
            }
        }

        let screen = ui.ctx().screen_rect();
        let above = rect.top() - screen.top();
        let below = screen.bottom() - rect.bottom();
        let side = if below < 260.0 && above > below {
            AboveOrBelow::Above
        } else {
            AboveOrBelow::Below
        };
        let height = (above.max(below) - 41.0).clamp(68.0, 225.0);
        egui::popup::popup_above_or_below_widget(
            ui,
            popup_id,
            &response.with_new_rect(rect),
            side,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                if matches.is_empty() {
                    ui.label(theme::text(
                        "No demo city matches that search.",
                        theme::strong(13.0),
                        INK,
                    ));
                    ui.label(theme::text(
                        "Try a city, region, or country.",
                        theme::sans(12.0),
                        MUTED,
                    ));
                    return None;
                }
                ui.label(theme::kicker(
                    if self.query.trim().is_empty() {
                        "DEMO LOCATIONS"
                    } else {
                        "MATCHING LOCATIONS"
                    },
                    MUTED,
                ));
                ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let mut choice = None;
                        for (index, &place) in matches.iter().enumerate() {
                            let label = if place.city == place.country {
                                place.city.to_owned()
                            } else {
                                place.qualified_name()
                            };
                            let button = Button::new(theme::text(label, theme::sans(13.0), INK))
                                .selected(index == self.active)
                                .corner_radius(6)
                                .truncate();
                            let row = ui.add_sized([ui.available_width(), 30.0], button);
                            if index == self.active && step != 0 {
                                row.scroll_to_me(Some(Align::Center));
                            }
                            if row.clicked() {
                                choice = Some(place);
                            }
                        }
                        choice
                    })
                    .inner
            },
        )
        .flatten()
    }
}
