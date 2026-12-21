use crate::{
    archive::{
        days_in_month, CalendarDay, DayHistory, Edition, Units, Weather, FIRST_YEAR, NORMAL_YEARS,
    },
    theme::{self, Icon, COLD, DARK, GREEN, HOT, INK, LIGHT, LIGHT_MUTED, MUTED, WET},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    pos2, vec2, Align, Align2, Button, Color32, ComboBox, Frame, Grid, Layout, Margin, Sense,
    Stroke, Ui,
};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub struct DateControls {
    pub date: Option<NaiveDate>,
    pub show_history: bool,
}

pub fn date_bar(
    ui: &mut Ui,
    date: NaiveDate,
    today: NaiveDate,
    history: &DayHistory,
) -> DateControls {
    let width = ui.available_width();
    theme::card()
        .inner_margin(Margin::symmetric(13, 7))
        .show(ui, |ui| {
            ui.set_width(width - 28.0);
            let show_chart = |ui: &mut Ui| {
                theme::chip(ui, "Temperature history ↓", false)
                    .on_hover_text("See daily highs and lows for every available year")
                    .clicked()
            };
            let draw_date = |ui: &mut Ui| {
                let mut choice = None;
                ui.horizontal(|ui| {
                    let (icon, _) = ui.allocate_exact_size(vec2(21.0, 28.0), Sense::hover());
                    Icon::Calendar.paint(ui.painter(), icon.center(), 19.0, GREEN);
                    ui.label(theme::kicker("CALENDAR DAY", MUTED));
                    choice = calendar_picker(ui, date, today);
                });
                ui.horizontal(|ui| {
                    let year = date.year();
                    ui.label(theme::kicker("YEAR", MUTED));
                    for (label, older, hint) in [
                        ("‹", true, "Previous available year"),
                        ("›", false, "Next available year"),
                    ] {
                        if !older {
                            ComboBox::from_id_salt("archive-year")
                                .width(72.0)
                                .height(288.0)
                                .selected_text(theme::text(
                                    year.to_string(),
                                    theme::strong(13.0),
                                    INK,
                                ))
                                .show_ui(ui, |ui| {
                                    ui.spacing_mut().interact_size.y = 25.0;
                                    ui.spacing_mut().button_padding.x = 5.0;
                                    Grid::new("year-grid")
                                        .spacing(vec2(6.0, 3.0))
                                        .show(ui, |ui| {
                                            for (index, edition) in
                                                history.editions.iter().enumerate()
                                            {
                                                let y = edition.date.year();
                                                if grid_option(
                                                    ui,
                                                    y.to_string(),
                                                    [42.0, 25.0],
                                                    y == year,
                                                ) {
                                                    choice = Some(edition.date);
                                                }
                                                if index % 5 == 4 {
                                                    ui.end_row();
                                                }
                                            }
                                        });
                                });
                        }
                        let adjacent = history.adjacent(year, older);
                        if ui
                            .add_enabled_ui(adjacent.is_some(), |ui| theme::chip(ui, label, false))
                            .inner
                            .on_hover_text(hint)
                            .on_disabled_hover_text(hint)
                            .clicked()
                        {
                            choice = adjacent;
                        }
                    }
                });
                choice
            };
            let draw_shortcuts = |ui: &mut Ui| {
                let mut shortcut = None;
                ui.horizontal(|ui| {
                    if theme::chip(ui, "Today", date == today)
                        .on_hover_text("Return to the current day in this city")
                        .clicked()
                    {
                        shortcut = Some(today);
                    }
                    for (label, offset) in [("Last year", 1), ("10 years ago", 10)] {
                        let target_year = today.year() - offset;
                        let target = history.in_year(target_year).map(|e| e.date);
                        let response = ui
                            .add_enabled_ui(target.is_some(), |ui| {
                                theme::chip(ui, label, target == Some(date))
                            })
                            .inner;
                        let hint = if let Some(target) = target {
                            format!("Open {}", target.format("%B %-d, %Y"))
                        } else {
                            format!(
                                "No {} edition in {}",
                                CalendarDay::from(date).short_label(),
                                target_year
                            )
                        };
                        if response
                            .on_hover_text(&hint)
                            .on_disabled_hover_text(hint)
                            .clicked()
                        {
                            shortcut = target;
                        }
                    }
                });
                shortcut
            };
            let (choice, show_history) = if width >= 945.0 {
                ui.horizontal(|ui| {
                    let date = draw_date(ui);
                    ui.add_space(8.0);
                    let shortcut = draw_shortcuts(ui);
                    let show_history = ui
                        .with_layout(Layout::right_to_left(Align::Center), show_chart)
                        .inner;
                    (shortcut.or(date), show_history)
                })
                .inner
            } else {
                let date = draw_date(ui);
                let shortcut = draw_shortcuts(ui);
                (shortcut.or(date), show_chart(ui))
            };
            if date.month() == 2 && date.day() == 29 {
                ui.label(theme::text(
                    "Only leap years have a February 29 edition.",
                    theme::sans(11.0),
                    MUTED,
                ));
            }
            DateControls {
                date: choice,
                show_history,
            }
        })
        .inner
}

fn calendar_picker(ui: &mut Ui, date: NaiveDate, today: NaiveDate) -> Option<NaiveDate> {
    let mut month = date.month();
    let mut day = date.day();
    ComboBox::from_id_salt("calendar-month")
        .width(60.0)
        .selected_text(theme::text(
            MONTHS[month as usize - 1],
            theme::strong(13.0),
            INK,
        ))
        .show_ui(ui, |ui| {
            ui.spacing_mut().interact_size.y = 28.0;
            ui.spacing_mut().button_padding.x = 5.0;
            Grid::new("calendar-months")
                .spacing(vec2(6.0, 4.0))
                .show(ui, |ui| {
                    for (index, name) in MONTHS.iter().enumerate() {
                        let candidate = index as u32 + 1;
                        if grid_option(ui, *name, [40.0, 28.0], month == candidate) {
                            month = candidate;
                        }
                        if candidate % 4 == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
    day = day.min(days_in_month(month));
    ComboBox::from_id_salt("calendar-day")
        .width(48.0)
        .selected_text(theme::text(day.to_string(), theme::strong(13.0), INK))
        .show_ui(ui, |ui| {
            ui.spacing_mut().interact_size.y = 28.0;
            ui.spacing_mut().button_padding.x = 5.0;
            Grid::new("calendar-days")
                .spacing(vec2(6.0, 4.0))
                .show(ui, |ui| {
                    for candidate in 1..=days_in_month(month) {
                        if grid_option(ui, candidate.to_string(), [26.0, 28.0], day == candidate) {
                            day = candidate;
                        }
                        if candidate % 7 == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
    if month != date.month() || day != date.day() {
        CalendarDay::new(month, day)?.resolve(date.year(), today)
    } else {
        None
    }
}

fn grid_option(ui: &mut Ui, label: impl Into<String>, size: [f32; 2], selected: bool) -> bool {
    let button = Button::new(theme::text(label, theme::strong(12.0), INK))
        .selected(selected)
        .corner_radius(6);
    ui.add_sized(size, button).clicked()
}

pub fn records(
    ui: &mut Ui,
    history: &DayHistory,
    edition: Edition,
    units: Units,
) -> Option<NaiveDate> {
    let day = CalendarDay::from(edition.date).short_label();
    let last_year = history.editions[0].date.year();
    let first_year = history.editions.last().unwrap().date.year();
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.label(theme::text("The record book", theme::display(29.0), INK));
        ui.add_space(5.0);
        theme::badge(ui, theme::kicker(day.to_uppercase(), GREEN), theme::MINT);
        if width >= 480.0 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::text(
                    format!(
                        "{first_year}–{last_year}  ·  {} editions",
                        history.editions.len()
                    ),
                    theme::sans(12.0),
                    MUTED,
                ));
            });
        }
    });
    ui.add_space(5.0);

    let extremes = history.records;
    let highs = [
        RecordCard {
            label: "HIGHEST DAILY HIGH",
            record: extremes.highest_high,
            value: units.temp(extremes.highest_high.weather.high_c),
            color: HOT,
            bg: Color32::from_rgb(248, 235, 226),
            icon: Icon::Up,
            secondary: false,
        },
        RecordCard {
            label: "LOWEST DAILY HIGH",
            record: extremes.lowest_high,
            value: units.temp(extremes.lowest_high.weather.high_c),
            color: COLD,
            bg: Color32::from_rgb(232, 240, 245),
            icon: Icon::Down,
            secondary: true,
        },
    ];
    let lows = [
        RecordCard {
            label: "HIGHEST DAILY LOW",
            record: extremes.highest_low,
            value: units.temp(extremes.highest_low.weather.low_c),
            color: HOT,
            bg: Color32::from_rgb(248, 235, 226),
            icon: Icon::Up,
            secondary: true,
        },
        RecordCard {
            label: "LOWEST DAILY LOW",
            record: extremes.lowest_low,
            value: units.temp(extremes.lowest_low.weather.low_c),
            color: COLD,
            bg: Color32::from_rgb(232, 240, 245),
            icon: Icon::Down,
            secondary: false,
        },
    ];
    let precipitation = RecordCard {
        label: "WETTEST DAY",
        record: extremes.wettest,
        value: units.precip(extremes.wettest.weather.precip_mm),
        color: WET,
        bg: Color32::from_rgb(232, 241, 228),
        icon: Icon::Drop,
        secondary: false,
    };
    let groups: [(&str, &[RecordCard]); 3] = [
        ("DAILY HIGHS", &highs),
        ("DAILY LOWS", &lows),
        ("PRECIPITATION", std::slice::from_ref(&precipitation)),
    ];
    let row = |ui: &mut Ui, groups: &[(&str, &[RecordCard])], fractions: &[f32]| {
        theme::columns(ui, fractions, 10.0, |cols| {
            cols.iter_mut()
                .zip(groups)
                .fold(None, |choice, (col, &(title, cards))| {
                    record_group(col, title, cards, edition.date).or(choice)
                })
        })
    };
    let width = ui.available_width();
    if width >= 840.0 {
        row(ui, &groups, &[0.37, 0.37, 0.26])
    } else if width >= 300.0 {
        let choice = row(ui, &groups[..2], &[0.5; 2]);
        ui.add_space(5.0);
        record_group(ui, groups[2].0, groups[2].1, edition.date).or(choice)
    } else {
        let mut choice = None;
        for (title, cards) in groups {
            choice = record_group(ui, title, cards, edition.date).or(choice);
        }
        choice
    }
}

fn record_group(
    ui: &mut Ui,
    title: &str,
    cards: &[RecordCard],
    selected: NaiveDate,
) -> Option<NaiveDate> {
    let width = ui.available_width();
    theme::card()
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(width - 18.0);
            ui.label(theme::kicker(title, GREEN));
            let mut choice = None;
            for card in cards {
                if card.show(ui, selected) {
                    choice = Some(card.record.date);
                }
            }
            choice
        })
        .inner
}

struct RecordCard {
    label: &'static str,
    record: Edition,
    value: String,
    color: Color32,
    bg: Color32,
    icon: Icon,
    secondary: bool,
}

impl RecordCard {
    fn show(&self, ui: &mut Ui, selected: NaiveDate) -> bool {
        let width = ui.available_width();
        let inline = width >= 330.0;
        let value_size = match (self.secondary, inline) {
            (false, true) => 26.0,
            (false, false) => 23.0,
            (true, true) => 19.0,
            (true, false) => 18.0,
        };
        let year = self.record.date.year();
        let year_label = if width >= 220.0 {
            format!("Set in {year} ↗")
        } else {
            format!("{year} ↗")
        };
        let title = |ui: &mut Ui| {
            ui.label(theme::text(
                self.label,
                theme::strong(if inline && !self.secondary {
                    10.5
                } else {
                    10.0
                }),
                self.color,
            ));
        };
        let details = |ui: &mut Ui| {
            let clicked = theme::chip(ui, &year_label, self.record.date == selected)
                .on_hover_text(format!("Open {}", self.record.date.format("%B %-d, %Y")))
                .clicked();
            ui.label(theme::text(
                &self.value,
                theme::display(value_size),
                self.color,
            ));
            clicked
        };
        Frame::new()
            .fill(self.bg)
            .corner_radius(8)
            .inner_margin(Margin::symmetric(8, if self.secondary { 2 } else { 4 }))
            .show(ui, |ui| {
                ui.set_width(width - 16.0);
                ui.spacing_mut().interact_size.y = 23.0;
                if !inline {
                    title(ui);
                }
                ui.horizontal(|ui| {
                    if inline {
                        let (rect, _) = ui.allocate_exact_size(vec2(15.0, 16.0), Sense::hover());
                        let size = if self.secondary { 14.0 } else { 17.0 };
                        self.icon
                            .paint(ui.painter(), rect.center(), size, self.color);
                        title(ui);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), details)
                        .inner
                })
                .inner
            })
            .inner
    }
}

pub fn reading(
    ui: &mut Ui,
    edition: Edition,
    today: NaiveDate,
    history: &DayHistory,
    units: Units,
) {
    let width = ui.available_width();
    let normal = history.normal;
    let w = edition.weather;
    let compact = width < 425.0;
    let pad = if compact { 14 } else { 19 };
    Frame::new()
        .fill(DARK)
        .corner_radius(12)
        .inner_margin(Margin::symmetric(pad, 10))
        .show(ui, |ui| {
            ui.set_width(width - 2.0 * f32::from(pad));
            ui.spacing_mut().interact_size.y = 17.0;
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::kicker(
                    format!("SELECTED EDITION  /  {}", edition.date.format("%Y")),
                    LIGHT_MUTED,
                ));
                if ui.available_width() >= 168.0 && history.normal_samples > 0 {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(theme::text(
                            "1991–2020 baseline",
                            theme::sans(11.0),
                            LIGHT_MUTED,
                        ))
                        .on_hover_text(format!(
                            "Average of {} simulated editions from 1991 through 2020",
                            history.normal_samples
                        ));
                    });
                }
            });
            let show_blurbs = history.normal_samples > 0;
            let inline_blurbs = show_blurbs && width >= 620.0;
            ui.horizontal(|ui| {
                ui.label(theme::text(
                    if edition.date == today {
                        "Today vs average"
                    } else {
                        "This day vs average"
                    },
                    theme::display(if compact { 25.0 } else { 30.0 }),
                    LIGHT,
                ));
                if inline_blurbs {
                    temperature_blurbs(ui, w, normal, units);
                }
            });
            if show_blurbs && !inline_blurbs {
                ui.horizontal_wrapped(|ui| temperature_blurbs(ui, w, normal, units));
            }
            ui.add_space(3.0);

            let values = [
                (
                    "DAILY HIGH",
                    units.temp(w.high_c),
                    units.temp(normal.high_c),
                ),
                ("DAILY LOW", units.temp(w.low_c), units.temp(normal.low_c)),
                (
                    "PRECIPITATION",
                    units.precip(w.precip_mm),
                    units.precip(normal.precip_mm),
                ),
            ];
            theme::columns(ui, &[0.31, 0.31, 0.38], 8.0, |cols| {
                for (col, (label, value, normal)) in cols.iter_mut().zip(values) {
                    col.label(theme::text(
                        label,
                        theme::strong(if compact { 9.0 } else { 10.5 }),
                        LIGHT_MUTED,
                    ));
                    col.label(theme::text(
                        value,
                        theme::display(if compact { 26.0 } else { 36.0 }),
                        LIGHT,
                    ));
                    let baseline = if history.normal_samples == 0 {
                        "No average".to_owned()
                    } else {
                        format!("Avg. {normal}")
                    };
                    col.label(theme::text(baseline, theme::sans(11.5), LIGHT_MUTED));
                }
            });
            ui.add_space(4.0);
            high_range(ui, edition, history, units);
        });
}

fn temperature_blurbs(ui: &mut Ui, weather: Weather, average: Weather, units: Units) {
    for (name, delta) in [
        ("High", weather.high_c - average.high_c),
        ("Low", weather.low_c - average.low_c),
    ] {
        let diff = units.delta(delta);
        let (label, color) = match diff.cmp(&0) {
            std::cmp::Ordering::Greater => (
                format!("{name} {diff}{} warmer", units.degree_unit()),
                Color32::from_rgb(249, 209, 159),
            ),
            std::cmp::Ordering::Less => (
                format!("{name} {}{} cooler", diff.abs(), units.degree_unit()),
                Color32::from_rgb(186, 222, 242),
            ),
            std::cmp::Ordering::Equal => (format!("{name} near average"), LIGHT_MUTED),
        };
        theme::badge(
            ui,
            theme::text(label, theme::strong(11.5), color),
            Color32::from_rgb(53, 82, 68),
        );
    }
}

fn high_range(ui: &mut Ui, edition: Edition, history: &DayHistory, units: Units) {
    let min = history.records.lowest_high.weather.high_c;
    let max = history.records.highest_high.weather.high_c;
    let selected = edition.weather.high_c;
    let normal = history.normal.high_c;
    let gold = Color32::from_rgb(246, 199, 127);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::kicker("HIGHS ACROSS THE ARCHIVE", LIGHT_MUTED));
        if ui.available_width() >= 110.0 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                marker_label(ui, "Selected", gold, true);
                if history.normal_samples > 0 {
                    marker_label(ui, "Avg.", LIGHT_MUTED, false);
                }
            });
        }
    });
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
    let left = rect.left() + 5.0;
    let right = rect.right() - 5.0;
    let y = rect.center().y;
    let at = |value: f64| {
        let fraction = if (max - min).abs() > f64::EPSILON {
            ((value - min) / (max - min)).clamp(0.0, 1.0)
        } else {
            0.5
        };
        pos2(theme::lerp(left..right, fraction as f32), y)
    };
    ui.painter().line_segment(
        [pos2(left, y), pos2(right, y)],
        Stroke::new(5.0, Color32::from_rgb(89, 121, 103)),
    );
    if history.normal_samples > 0 {
        let normal = at(normal);
        ui.painter().line_segment(
            [normal - vec2(0.0, 6.0), normal + vec2(0.0, 6.0)],
            Stroke::new(2.0, LIGHT_MUTED),
        );
    }
    ui.painter()
        .circle(at(selected), 5.7, gold, Stroke::new(1.0, DARK));
    let (labels, _) = ui.allocate_exact_size(vec2(ui.available_width(), 15.0), Sense::hover());
    ui.painter().text(
        labels.left_center(),
        Align2::LEFT_CENTER,
        format!("{} lowest high", units.temp(min)),
        theme::sans(10.5),
        LIGHT_MUTED,
    );
    ui.painter().text(
        labels.right_center(),
        Align2::RIGHT_CENTER,
        format!("{} highest high", units.temp(max)),
        theme::sans(10.5),
        LIGHT_MUTED,
    );
}

fn marker_label(ui: &mut Ui, label: &str, color: Color32, dot: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(theme::text(label, theme::sans(10.0), color));
        let (rect, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
        let md = rect.center();
        if dot {
            ui.painter().circle_filled(md, 2.7, color);
        } else {
            ui.painter().line_segment(
                [md - vec2(0.0, 3.5), md + vec2(0.0, 3.5)],
                Stroke::new(1.3, color),
            );
        }
    });
}

pub fn comparisons(
    ui: &mut Ui,
    edition: Edition,
    history: &DayHistory,
    units: Units,
) -> Option<NaiveDate> {
    let width = ui.available_width();
    let compact = width < 560.0;
    let day = CalendarDay::from(edition.date);
    let year = edition.date.year();
    let fractions: &[f32] = if compact {
        &[0.25, 0.17, 0.16, 0.20, 0.22]
    } else {
        &[0.28, 0.16, 0.16, 0.20, 0.20]
    };
    let gap = if compact { 4.0 } else { 8.0 };
    theme::card()
        .inner_margin(Margin::symmetric(if compact { 10 } else { 18 }, 10))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 21.0;
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::text(
                    format!("Compare editions for {}", day.short_label()),
                    theme::display(23.0),
                    INK,
                ));
                if ui.available_width() > 162.0 {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(theme::kicker("SAME CALENDAR DAY", GREEN));
                    });
                }
            });
            ui.add_space(4.0);
            theme::rule(ui);
            let headers = if compact {
                ["YEAR", "HIGH", "LOW", "PRECIP.", "HIGH Δ"]
            } else {
                [
                    "EDITION",
                    "DAILY HIGH",
                    "DAILY LOW",
                    "PRECIPITATION",
                    "HIGH VS. AVG.",
                ]
            };
            theme::columns(ui, fractions, gap, |cols| {
                for (col, label) in cols.iter_mut().zip(headers) {
                    col.label(theme::text(label, theme::strong(10.0), MUTED));
                }
            });
            let mut choice = None;
            for (year, hint) in [
                (year, "Selected"),
                (year - 1, "1 year earlier"),
                (year - 10, "10 years earlier"),
            ] {
                theme::rule(ui);
                let other = history.in_year(year);
                theme::columns(ui, fractions, gap, |cols| {
                    cols[0].horizontal_wrapped(|ui| {
                        if let Some(other) = other {
                            if theme::chip(ui, &year.to_string(), other.date == edition.date)
                                .on_hover_text(format!("Open {}", other.date.format("%B %-d, %Y")))
                                .clicked()
                            {
                                choice = Some(other.date);
                            }
                        } else {
                            ui.label(theme::text(year.to_string(), theme::strong(12.0), MUTED));
                        }
                        if !compact {
                            ui.label(theme::text(hint, theme::sans(11.0), MUTED));
                        }
                    });

                    if let Some(other) = other {
                        let weather = other.weather;
                        let diff = units.delta(weather.high_c - history.normal.high_c);
                        let (label, color) = if history.normal_samples == 0 {
                            ("—".to_owned(), MUTED)
                        } else if diff == 0 {
                            (format!("0{}", units.degree_unit()), MUTED)
                        } else {
                            (
                                format!("{diff:+}{}", units.degree_unit()),
                                if diff > 0 { HOT } else { COLD },
                            )
                        };
                        let values = [
                            (units.temp(weather.high_c), INK),
                            (units.temp(weather.low_c), INK),
                            (units.precip(weather.precip_mm), INK),
                            (label, color),
                        ];
                        for (col, (label, color)) in cols[1..].iter_mut().zip(values) {
                            col.add_space(3.0);
                            col.label(theme::text(label, theme::sans(12.0), color));
                        }
                    } else {
                        for col in &mut cols[1..] {
                            col.label(theme::text("—", theme::sans(12.0), MUTED))
                                .on_hover_text("No edition for this day in that year");
                        }
                    }
                });
            }
            choice
        })
        .inner
}

pub fn method_note(ui: &mut Ui) {
    ui.label(theme::text(
        format!("Demo archive starts in {FIRST_YEAR}. Averages use simulated editions from {}–{}. A single day’s difference from average isn’t evidence of climate change.", NORMAL_YEARS.start(), NORMAL_YEARS.end()),
        theme::sans(11.5), MUTED,
    ));
}
