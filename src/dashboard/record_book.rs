//! "The record book": the day's extremes across the whole archive, each linking to the year that set it.

use crate::{
    archive::{CalendarDay, Edition, Records, Units},
    icons::Icon,
    layout,
    selection::Selection,
    theme::{self, Palette},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{vec2, Align, Color32, Frame, Layout, Margin, Sense, Ui};

#[cfg(test)]
mod tests;

/// From this width the three groups share a row. Narrower, the precipitation group drops below the other two...
const THREE_GROUPS_MIN_WIDTH: f32 = 840.0;
/// ...and below this width every group gets a row of its own.
const TWO_GROUPS_MIN_WIDTH: f32 = 300.0;
/// From this width a card's label, year link and value fit on one line.
const ONE_LINE_CARD_MIN_WIDTH: f32 = 330.0;
/// From this width the year link reads "Set in 2019 ↗" rather than "2019 ↗".
const SPELLED_OUT_LINK_MIN_WIDTH: f32 = 220.0;
/// From this width a group's title is spelled out rather than shortened.
const SPELLED_OUT_TITLE_MIN_WIDTH: f32 = 215.0;
/// From this width the header also states the years covered.
const YEARS_NOTE_MIN_WIDTH: f32 = 480.0;
/// How far the quieter records' colors move toward the page's muted colors (0 to 1).
const SOFTENING: f32 = 0.5;

pub fn show(ui: &mut Ui, selection: &Selection, units: Units) -> Option<NaiveDate> {
    header(ui, selection);
    ui.add_space(5.0);

    let groups = groups(&selection.history.records, units);
    let selected = selection.date();
    let width = ui.available_width();
    if width >= THREE_GROUPS_MIN_WIDTH {
        group_row(ui, &groups, &[0.37, 0.37, 0.26], selected)
    } else if width >= TWO_GROUPS_MIN_WIDTH {
        let top = group_row(ui, &groups[..2], &[0.5; 2], selected);
        ui.add_space(5.0);
        group_card(ui, &groups[2], selected).or(top)
    } else {
        groups.iter().fold(None, |picked, group| {
            group_card(ui, group, selected).or(picked)
        })
    }
}

fn header(ui: &mut Ui, selection: &Selection) {
    let colors = theme::colors(ui);
    let history = &selection.history;
    let day = CalendarDay::from(selection.date()).short_label();
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.label(theme::text(
            "The record book",
            theme::display(29.0),
            colors.ink,
        ));
        ui.add_space(5.0);
        theme::badge(
            ui,
            theme::kicker(day.to_uppercase(), colors.green),
            colors.mint,
        );
        if width >= YEARS_NOTE_MIN_WIDTH {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::text(
                    format!(
                        "{}–{}  ·  {} editions",
                        history.years.start(),
                        history.years.end(),
                        history.editions.len()
                    ),
                    theme::sans(12.0),
                    colors.muted,
                ));
            });
        }
    });
}

/// A titled box of related record cards.
struct Group {
    title: &'static str,
    /// Used when the box is too narrow for the full title.
    short_title: &'static str,
    muted: bool,
    cards: Vec<RecordCard>,
}

/// Pair the highest high with the lowest low. The opposite pair is the same size, but muted.
fn groups(records: &Records, units: Units) -> [Group; 3] {
    let high_card = |label, edition: Edition, tone| RecordCard {
        label,
        edition,
        value: units.temp(edition.weather.high_c),
        tone,
    };
    let low_card = |label, edition: Edition, tone| RecordCard {
        label,
        edition,
        value: units.temp(edition.weather.low_c),
        tone,
    };
    [
        Group {
            title: "HOTTEST DAY & COLDEST NIGHT",
            short_title: "HOTTEST & COLDEST",
            muted: false,
            cards: vec![
                high_card("HIGHEST DAILY HIGH", records.highest_high, Tone::Hot),
                low_card("LOWEST DAILY LOW", records.lowest_low, Tone::Cold),
            ],
        },
        Group {
            title: "COOLEST DAY & WARMEST NIGHT",
            short_title: "COOLEST & WARMEST",
            muted: true,
            cards: vec![
                high_card("LOWEST DAILY HIGH", records.lowest_high, Tone::Cold),
                low_card("HIGHEST DAILY LOW", records.highest_low, Tone::Hot),
            ],
        },
        Group {
            title: "PRECIPITATION",
            short_title: "PRECIPITATION",
            muted: false,
            cards: vec![RecordCard {
                label: "WETTEST DAY",
                edition: records.wettest,
                value: units.precip(records.wettest.weather.precip_mm),
                tone: Tone::Wet,
            }],
        },
    ]
}

fn group_row(
    ui: &mut Ui,
    groups: &[Group],
    fractions: &[f32],
    selected: NaiveDate,
) -> Option<NaiveDate> {
    layout::columns(ui, fractions, 10.0, |columns| {
        columns
            .iter_mut()
            .zip(groups)
            .fold(None, |picked, (column, group)| {
                group_card(column, group, selected).or(picked)
            })
    })
}

fn group_card(ui: &mut Ui, group: &Group, selected: NaiveDate) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let inner_width = ui.available_width() - 18.0;
    theme::card(ui)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(inner_width);
            let title = if inner_width >= SPELLED_OUT_TITLE_MIN_WIDTH {
                group.title
            } else {
                group.short_title
            };
            let color = if group.muted {
                colors.muted
            } else {
                colors.green
            };
            ui.label(theme::kicker(title, color));
            group.cards.iter().fold(None, |picked, card| {
                card.show(ui, selected, group.muted).or(picked)
            })
        })
        .inner
}

/// What a record is about, which decides its colors and icon.
#[derive(Clone, Copy)]
enum Tone {
    Hot,
    Cold,
    Wet,
}

impl Tone {
    /// The color of the text and icon, and the tint behind them.
    fn colors(self, palette: &Palette, muted: bool) -> (Color32, Color32) {
        let (color, tint) = match self {
            Self::Hot => (palette.hot, palette.hot_tint),
            Self::Cold => (palette.cold, palette.cold_tint),
            Self::Wet => (palette.wet, palette.wet_tint),
        };
        if muted {
            (
                color.lerp_to_gamma(palette.muted, SOFTENING),
                tint.lerp_to_gamma(palette.card, SOFTENING),
            )
        } else {
            (color, tint)
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Hot => Icon::Up,
            Self::Cold => Icon::Down,
            Self::Wet => Icon::Drop,
        }
    }
}

struct RecordCard {
    label: &'static str,
    edition: Edition,
    value: String,
    tone: Tone,
}

impl RecordCard {
    /// Shows the card. Returns the record's date if its year link was clicked.
    fn show(&self, ui: &mut Ui, selected: NaiveDate, muted: bool) -> Option<NaiveDate> {
        let colors = theme::colors(ui);
        let width = ui.available_width();
        let one_line = width >= ONE_LINE_CARD_MIN_WIDTH;
        let (color, tint) = self.tone.colors(colors, muted);
        let link_color = if muted { colors.muted } else { colors.ink };
        let year = self.edition.date.year();
        let link_text = if width >= SPELLED_OUT_LINK_MIN_WIDTH {
            format!("Set in {year} ↗")
        } else {
            format!("{year} ↗")
        };

        let label = |ui: &mut Ui| {
            ui.label(theme::text(
                self.label,
                theme::strong(if one_line { 10.5 } else { 10.0 }),
                color,
            ));
        };
        let link_and_value = |ui: &mut Ui| {
            let clicked =
                theme::colored_chip(ui, &link_text, self.edition.date == selected, link_color)
                    .on_hover_text(format!("Open {}", self.edition.date.format("%B %-d, %Y")))
                    .clicked();
            ui.label(theme::text(
                &self.value,
                theme::display(if one_line { 26.0 } else { 23.0 }),
                color,
            ));
            clicked
        };

        let clicked = Frame::new()
            .fill(tint)
            .corner_radius(8)
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.set_width(width - 16.0);
                ui.spacing_mut().interact_size.y = 23.0;
                if !one_line {
                    label(ui);
                }
                ui.horizontal(|ui| {
                    if one_line {
                        let (rect, _) = ui.allocate_exact_size(vec2(15.0, 16.0), Sense::hover());
                        self.tone
                            .icon()
                            .paint(ui.painter(), rect.center(), 17.0, color);
                        label(ui);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), link_and_value)
                        .inner
                })
                .inner
            })
            .inner;
        clicked.then_some(self.edition.date)
    }
}
