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

/// From this width the three groups share a row. Narrower, the precipitation group drops below the other two...
const THREE_GROUPS_MIN_WIDTH: f32 = 840.0;
/// ...and below this width every group gets a row of its own.
const TWO_GROUPS_MIN_WIDTH: f32 = 300.0;
/// From this width a card's label, year link and value fit on one line.
const ONE_LINE_CARD_MIN_WIDTH: f32 = 330.0;
/// From this width the year link reads "Set in 2019 ↗" rather than "2019 ↗".
const SPELLED_OUT_LINK_MIN_WIDTH: f32 = 220.0;
/// From this width the header also states the years covered.
const YEARS_NOTE_MIN_WIDTH: f32 = 480.0;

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
    cards: Vec<RecordCard>,
}

fn groups(records: &Records, units: Units) -> [Group; 3] {
    let high_card = |label, edition: Edition, tone, prominence| RecordCard {
        label,
        edition,
        value: units.temp(edition.weather.high_c),
        tone,
        prominence,
    };
    let low_card = |label, edition: Edition, tone, prominence| RecordCard {
        label,
        edition,
        value: units.temp(edition.weather.low_c),
        tone,
        prominence,
    };
    [
        Group {
            title: "DAILY HIGHS",
            cards: vec![
                high_card(
                    "HIGHEST DAILY HIGH",
                    records.highest_high,
                    Tone::Hot,
                    Prominence::Primary,
                ),
                high_card(
                    "LOWEST DAILY HIGH",
                    records.lowest_high,
                    Tone::Cold,
                    Prominence::Secondary,
                ),
            ],
        },
        Group {
            title: "DAILY LOWS",
            cards: vec![
                low_card(
                    "HIGHEST DAILY LOW",
                    records.highest_low,
                    Tone::Hot,
                    Prominence::Secondary,
                ),
                low_card(
                    "LOWEST DAILY LOW",
                    records.lowest_low,
                    Tone::Cold,
                    Prominence::Primary,
                ),
            ],
        },
        Group {
            title: "PRECIPITATION",
            cards: vec![RecordCard {
                label: "WETTEST DAY",
                edition: records.wettest,
                value: units.precip(records.wettest.weather.precip_mm),
                tone: Tone::Wet,
                prominence: Prominence::Primary,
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
    let width = ui.available_width();
    theme::card(ui)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(width - 18.0);
            ui.label(theme::kicker(group.title, colors.green));
            group
                .cards
                .iter()
                .fold(None, |picked, card| card.show(ui, selected).or(picked))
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
    fn color(self, colors: &Palette) -> Color32 {
        match self {
            Self::Hot => colors.hot,
            Self::Cold => colors.cold,
            Self::Wet => colors.wet,
        }
    }

    fn tint(self, colors: &Palette) -> Color32 {
        match self {
            Self::Hot => colors.hot_tint,
            Self::Cold => colors.cold_tint,
            Self::Wet => colors.wet_tint,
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

/// How much visual weight a card gets. The highest highs and lowest lows lead; their opposites stay
/// visible but smaller.
#[derive(Clone, Copy)]
enum Prominence {
    Primary,
    Secondary,
}

impl Prominence {
    fn value_size(self, one_line: bool) -> f32 {
        match (self, one_line) {
            (Self::Primary, true) => 26.0,
            (Self::Primary, false) => 23.0,
            (Self::Secondary, true) => 19.0,
            (Self::Secondary, false) => 18.0,
        }
    }

    fn label_size(self, one_line: bool) -> f32 {
        match (self, one_line) {
            (Self::Primary, true) => 10.5,
            _ => 10.0,
        }
    }

    fn icon_size(self) -> f32 {
        match self {
            Self::Primary => 17.0,
            Self::Secondary => 14.0,
        }
    }

    fn vertical_padding(self) -> i8 {
        match self {
            Self::Primary => 4,
            Self::Secondary => 2,
        }
    }
}

struct RecordCard {
    label: &'static str,
    edition: Edition,
    value: String,
    tone: Tone,
    prominence: Prominence,
}

impl RecordCard {
    /// Shows the card. Returns the record's date if its year link was clicked.
    fn show(&self, ui: &mut Ui, selected: NaiveDate) -> Option<NaiveDate> {
        let colors = theme::colors(ui);
        let width = ui.available_width();
        let one_line = width >= ONE_LINE_CARD_MIN_WIDTH;
        let color = self.tone.color(colors);
        let year = self.edition.date.year();
        let link_text = if width >= SPELLED_OUT_LINK_MIN_WIDTH {
            format!("Set in {year} ↗")
        } else {
            format!("{year} ↗")
        };

        let label = |ui: &mut Ui| {
            ui.label(theme::text(
                self.label,
                theme::strong(self.prominence.label_size(one_line)),
                color,
            ));
        };
        let link_and_value = |ui: &mut Ui| {
            let clicked = theme::chip(ui, &link_text, self.edition.date == selected)
                .on_hover_text(format!("Open {}", self.edition.date.format("%B %-d, %Y")))
                .clicked();
            ui.label(theme::text(
                &self.value,
                theme::display(self.prominence.value_size(one_line)),
                color,
            ));
            clicked
        };

        let clicked = Frame::new()
            .fill(self.tone.tint(colors))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(8, self.prominence.vertical_padding()))
            .show(ui, |ui| {
                ui.set_width(width - 16.0);
                ui.spacing_mut().interact_size.y = 23.0;
                if !one_line {
                    label(ui);
                }
                ui.horizontal(|ui| {
                    if one_line {
                        let (rect, _) = ui.allocate_exact_size(vec2(15.0, 16.0), Sense::hover());
                        self.tone.icon().paint(
                            ui.painter(),
                            rect.center(),
                            self.prominence.icon_size(),
                            color,
                        );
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
