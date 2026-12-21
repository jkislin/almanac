use crate::{
    archive::{days_in_month, CalendarDay, DayHistory, Edition, Units, FIRST_YEAR, NORMAL_YEARS},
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
            let mut choice = None;
            let mut show_history = false;
            let show_chart = |ui: &mut Ui| {
                theme::chip(ui, "Temperature history ↓", false)
                    .on_hover_text("See daily highs and lows for every available year")
                    .clicked()
            };
            ui.horizontal_wrapped(|ui| {
                ui.horizontal(|ui| {
                    let (icon, _) = ui.allocate_exact_size(vec2(21.0, 28.0), Sense::hover());
                    Icon::Calendar.paint(ui.painter(), icon.center(), 19.0, GREEN);
                    ui.label(theme::kicker("CALENDAR DAY", MUTED));
                    choice = calendar_picker(ui, date, today);
                });
                ui.add_space(8.0);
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
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if theme::chip(ui, "Today", date == today)
                        .on_hover_text("Return to the current day in this city")
                        .clicked()
                    {
                        choice = Some(today);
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
                            choice = target;
                        }
                    }
                });
                if width >= 945.0 {
                    show_history = ui
                        .with_layout(Layout::right_to_left(Align::Center), show_chart)
                        .inner;
                }
            });
            if width < 945.0 {
                show_history = show_chart(ui);
            }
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
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::text("The record book", theme::display(29.0), INK));
        ui.add_space(5.0);
        theme::badge(ui, theme::kicker(day.to_uppercase(), GREEN), theme::MINT);
        if ui.available_width() > 200.0 {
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
    let metrics = [
        RecordCard {
            label: "HIGHEST DAILY HIGH",
            record: extremes.highest_high,
            value: units.temp(extremes.highest_high.weather.high_c),
            color: HOT,
            bg: Color32::from_rgb(248, 235, 226),
            icon: Icon::Up,
        },
        RecordCard {
            label: "LOWEST DAILY HIGH",
            record: extremes.lowest_high,
            value: units.temp(extremes.lowest_high.weather.high_c),
            color: COLD,
            bg: Color32::from_rgb(232, 240, 245),
            icon: Icon::Down,
        },
        RecordCard {
            label: "HIGHEST DAILY LOW",
            record: extremes.highest_low,
            value: units.temp(extremes.highest_low.weather.low_c),
            color: HOT,
            bg: Color32::from_rgb(248, 235, 226),
            icon: Icon::Up,
        },
        RecordCard {
            label: "LOWEST DAILY LOW",
            record: extremes.lowest_low,
            value: units.temp(extremes.lowest_low.weather.low_c),
            color: COLD,
            bg: Color32::from_rgb(232, 240, 245),
            icon: Icon::Down,
        },
        RecordCard {
            label: "WETTEST DAY",
            record: extremes.wettest,
            value: units.precip(extremes.wettest.weather.precip_mm),
            color: WET,
            bg: Color32::from_rgb(232, 241, 228),
            icon: Icon::Drop,
        },
    ];
    let width = ui.available_width();
    let compact = width < 1100.0;
    let mut choice = None;
    let mut row = |ui: &mut Ui, group: &[RecordCard], fractions: &[f32]| {
        theme::columns(ui, fractions, 10.0, |cols| {
            for (col, metric) in cols.iter_mut().zip(group) {
                if metric.show(col, edition.date, compact) {
                    choice = Some(metric.record.date);
                }
            }
        });
    };
    if width >= 920.0 {
        row(ui, &metrics, &[0.2; 5]);
    } else {
        row(ui, &metrics[..2], &[0.5; 2]);
        ui.add_space(5.0);
        row(ui, &metrics[2..], &[1.0 / 3.0; 3]);
    }
    choice
}

struct RecordCard {
    label: &'static str,
    record: Edition,
    value: String,
    color: Color32,
    bg: Color32,
    icon: Icon,
}

impl RecordCard {
    fn show(&self, ui: &mut Ui, selected: NaiveDate, compact: bool) -> bool {
        let width = ui.available_width();
        let pad = if compact { 9 } else { 15 };
        Frame::new()
            .fill(self.bg)
            .corner_radius(11)
            .inner_margin(Margin::symmetric(pad, 6))
            .show(ui, |ui| {
                ui.set_width(width - f32::from(pad) * 2.0);
                ui.spacing_mut().interact_size.y = 27.0;
                let top = ui.next_widget_position();
                if !compact {
                    let icon = pos2(top.x + ui.available_width() - 15.0, top.y + 16.0);
                    ui.painter()
                        .circle_filled(icon, 15.5, Color32::from_white_alpha(155));
                    self.icon.paint(ui.painter(), icon, 19.0, self.color);
                }
                let title = if compact {
                    theme::text(self.label, theme::strong(9.5), self.color)
                } else {
                    theme::kicker(self.label, self.color)
                };
                ui.label(title);
                ui.label(theme::text(
                    &self.value,
                    theme::display(if compact { 25.0 } else { 37.0 }),
                    self.color,
                ));
                let year = self.record.date.year();
                let label = if compact {
                    format!("{year} ↗")
                } else {
                    format!("Set in {year} ↗")
                };
                let is_selected = self.record.date == selected;
                theme::chip(ui, &label, is_selected)
                    .on_hover_text(format!("Open {}", self.record.date.format("%B %-d, %Y")))
                    .clicked()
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
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::text(
                    if edition.date == today {
                        "Today vs. normal"
                    } else {
                        "This edition vs. normal"
                    },
                    theme::display(if compact { 25.0 } else { 30.0 }),
                    LIGHT,
                ));
                if history.normal_samples > 0 {
                    let diff = units.delta(w.high_c - normal.high_c);
                    let (label, color) = match diff.cmp(&0) {
                        std::cmp::Ordering::Greater => (
                            format!("High {}{} warmer", diff, units.degree_unit()),
                            Color32::from_rgb(249, 209, 159),
                        ),
                        std::cmp::Ordering::Less => (
                            format!("High {}{} cooler", diff.abs(), units.degree_unit()),
                            Color32::from_rgb(186, 222, 242),
                        ),
                        std::cmp::Ordering::Equal => ("High near normal".to_owned(), LIGHT_MUTED),
                    };
                    theme::badge(
                        ui,
                        theme::text(label, theme::strong(11.5), color),
                        Color32::from_rgb(53, 82, 68),
                    );
                }
            });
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
                        "No normal".to_owned()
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
