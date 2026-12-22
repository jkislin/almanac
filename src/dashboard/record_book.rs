//! The record book and links to the instances that set each record.

use super::open_date_hint;
use crate::{
    archive::{Instance, Units},
    icons::Icon,
    layout,
    selection::Selection,
    theme::{self, Palette},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{vec2, Color32, Frame, Margin, Ui};

#[cfg(test)]
mod tests;

/// Below this width precipitation drops below the two temperature groups.
const THREE_GROUPS_MIN_WIDTH: f32 = 840.0;
/// Below this width all three groups stack vertically.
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

pub(super) fn show(ui: &mut Ui, selection: &Selection, units: Units) -> Option<NaiveDate> {
    header(ui, selection);
    ui.add_space(5.0);

    let records = selection.history().records;
    let high_card = |label, instance: Instance, tone| RecordCard {
        label,
        date: instance.date,
        value: units.format_temperature(instance.weather.high_c),
        tone,
    };
    let low_card = |label, instance: Instance, tone| RecordCard {
        label,
        date: instance.date,
        value: units.format_temperature(instance.weather.low_c),
        tone,
    };
    let groups = [
        RecordGroup {
            title: "HOTTEST DAY & COLDEST NIGHT",
            short_title: "HOTTEST & COLDEST",
            muted: false,
            cards: &[
                high_card("HIGHEST DAILY HIGH", records.highest_high, Tone::Hot),
                low_card("LOWEST DAILY LOW", records.lowest_low, Tone::Cold),
            ],
        },
        RecordGroup {
            title: "COOLEST DAY & WARMEST NIGHT",
            short_title: "COOLEST & WARMEST",
            muted: true,
            cards: &[
                high_card("LOWEST DAILY HIGH", records.lowest_high, Tone::Cold),
                low_card("HIGHEST DAILY LOW", records.highest_low, Tone::Hot),
            ],
        },
        RecordGroup {
            title: "PRECIPITATION",
            short_title: "PRECIPITATION",
            muted: false,
            cards: &[RecordCard {
                label: "WETTEST DAY",
                date: records.wettest.date,
                value: units.format_precipitation(records.wettest.weather.precip_mm),
                tone: Tone::Wet,
            }],
        },
    ];
    let selected = selection.date();
    let width = ui.available_width();
    if width >= THREE_GROUPS_MIN_WIDTH {
        group_row(ui, &groups, &[0.37, 0.37, 0.26], selected)
    } else if width >= TWO_GROUPS_MIN_WIDTH {
        let temperatures = group_row(ui, &groups[..2], &[0.5; 2], selected);
        ui.add_space(5.0);
        group_card(ui, &groups[2], selected).or(temperatures)
    } else {
        groups.iter().fold(None, |picked, group| {
            group_card(ui, group, selected).or(picked)
        })
    }
}

fn header(ui: &mut Ui, selection: &Selection) {
    let colors = theme::colors(ui);
    let history = selection.history();
    let day = selection.calendar_day().short_label();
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
            let years = history.years();
            layout::right_to_left(ui, |ui| {
                ui.label(theme::text(
                    format!(
                        "{}–{}  ·  {} instances",
                        years.start(),
                        years.end(),
                        history.instances().len()
                    ),
                    theme::sans(12.0),
                    colors.muted,
                ));
            });
        }
    });
}

/// A titled group of records. Muting changes colors, not the size of its cards.
struct RecordGroup<'a> {
    title: &'static str,
    short_title: &'static str,
    muted: bool,
    cards: &'a [RecordCard],
}

fn group_row(
    ui: &mut Ui,
    groups: &[RecordGroup<'_>],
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

fn group_card(ui: &mut Ui, group: &RecordGroup<'_>, selected: NaiveDate) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(8, 6));
    layout::full_width_frame(ui, frame, |ui| {
        let title = if ui.available_width() >= SPELLED_OUT_TITLE_MIN_WIDTH {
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

/// A formatted record value and the date that its year button opens.
struct RecordCard {
    label: &'static str,
    date: NaiveDate,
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
        let year = self.date.year();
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
            let clicked = theme::colored_chip(ui, &link_text, self.date == selected, link_color)
                .on_hover_text(open_date_hint(self.date))
                .clicked();
            ui.label(theme::text(
                &self.value,
                theme::display(if one_line { 26.0 } else { 23.0 }),
                color,
            ));
            clicked
        };

        let frame = Frame::new()
            .fill(tint)
            .corner_radius(8)
            .inner_margin(Margin::symmetric(8, 4));
        let clicked = layout::full_width_frame(ui, frame, |ui| {
            ui.spacing_mut().interact_size.y = 23.0;
            if !one_line {
                label(ui);
            }
            ui.horizontal(|ui| {
                if one_line {
                    self.tone.icon().show(ui, vec2(15.0, 16.0), 17.0, color);
                    label(ui);
                }
                layout::right_to_left(ui, link_and_value)
            })
            .inner
        })
        .inner;
        clicked.then_some(self.date)
    }
}
