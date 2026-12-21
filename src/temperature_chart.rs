use crate::{
    archive::{DayHistory, Edition, Units},
    theme::{self, CARD, COLD, GREEN, HOT, INK, LINE, MUTED, PAPER},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    pos2, vec2, Align, Align2, Color32, CursorIcon, InnerResponse, Layout, Margin, Painter, Pos2,
    Rect, Sense, Shape, Stroke, StrokeKind, Ui,
};

const HIGH: Series = Series {
    name: "Daily high",
    color: HOT,
    celsius: |edition| edition.weather.high_c,
    dashed: false,
};
const LOW: Series = Series {
    name: "Daily low",
    color: COLD,
    celsius: |edition| edition.weather.low_c,
    dashed: true,
};

struct Series {
    name: &'static str,
    color: Color32,
    celsius: fn(&Edition) -> f64,
    dashed: bool,
}

impl Series {
    fn draw_line(&self, painter: &Painter, points: Vec<Pos2>) {
        let stroke = Stroke::new(1.7, self.color);
        if self.dashed {
            painter.extend(Shape::dashed_line(&points, stroke, 5.5, 3.5));
        } else {
            painter.add(Shape::line(points, stroke));
        }
    }

    fn legend(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let (rect, _) = ui.allocate_exact_size(vec2(21.0, 12.0), Sense::hover());
            self.draw_line(ui.painter(), vec![rect.left_center(), rect.right_center()]);
            ui.label(theme::text(self.name, theme::strong(11.5), self.color));
        });
    }
}

pub fn show(
    ui: &mut Ui,
    city: &str,
    selected: Edition,
    history: &DayHistory,
    units: Units,
) -> InnerResponse<ChartControls> {
    let width = ui.available_width();
    theme::card()
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(width - 34.0);
            ui.label(theme::kicker("YEAR BY YEAR", GREEN));
            let show_dashboard = ui
                .horizontal_wrapped(|ui| {
                    ui.spacing_mut().interact_size.y = 22.0;
                    ui.label(theme::text(
                        "Temperature history",
                        theme::display(27.0),
                        INK,
                    ));
                    let back = |ui: &mut Ui| {
                        theme::chip(ui, "Back to records ↑", false)
                            .on_hover_text("Return to the date controls and record book")
                            .clicked()
                    };
                    if ui.available_width() >= 130.0 {
                        ui.with_layout(Layout::right_to_left(Align::Center), back)
                            .inner
                    } else {
                        back(ui)
                    }
                })
                .inner;
            ui.label(theme::text(
                format!(
                    "{city} · {} · {} archive editions",
                    selected.date.format("%B %-d"),
                    history.editions.len()
                ),
                theme::sans(12.0),
                MUTED,
            ));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().interact_size.y = 20.0;
                HIGH.legend(ui);
                ui.add_space(6.0);
                LOW.legend(ui);
            });
            let inspected = plot(ui, selected, history, units);
            let reading = inspected.hovered.unwrap_or(selected);
            ui.label(theme::text(
                format!(
                    "{} year: {}  ·  High {}  ·  Low {}",
                    if reading.date == selected.date {
                        "Selected"
                    } else {
                        "Preview"
                    },
                    reading.date.year(),
                    units.temp(reading.weather.high_c),
                    units.temp(reading.weather.low_c)
                ),
                theme::strong(11.5),
                INK,
            ));
            ui.label(theme::text(
                "Hover for both temperatures. Click a year to open its edition.",
                theme::sans(11.0),
                MUTED,
            ));
            if selected.date.month() == 2 && selected.date.day() == 29 {
                ui.label(theme::text(
                    "Only leap years have a February 29 edition.",
                    theme::sans(11.0),
                    MUTED,
                ));
            }
            ChartControls {
                date: inspected.opened,
                show_dashboard,
            }
        })
}

pub struct ChartControls {
    pub date: Option<NaiveDate>,
    pub show_dashboard: bool,
}

struct PlotScale {
    area: Rect,
    first_year: i32,
    last_year: i32,
    coldest_tick: f64,
    hottest_tick: f64,
    degree_step: f64,
}

impl PlotScale {
    fn new(area: Rect, history: &DayHistory, units: Units) -> Option<Self> {
        let first_year = history.editions.last()?.date.year();
        let last_year = history.editions.first()?.date.year();
        let low = units.temperature(history.records.lowest_low.weather.low_c);
        let high = units.temperature(history.records.highest_high.weather.high_c);
        let degree_step = tick_step(((high - low) / 5.0).max(1.0));
        let coldest_tick = ((low - degree_step * 0.15) / degree_step).floor() * degree_step;
        let hottest_tick = ((high + degree_step * 0.15) / degree_step).ceil() * degree_step;
        Some(Self {
            area,
            first_year,
            last_year,
            coldest_tick,
            hottest_tick,
            degree_step,
        })
    }

    fn x(&self, year: i32) -> f32 {
        if self.first_year == self.last_year {
            self.area.center().x
        } else {
            let fraction =
                (year - self.first_year) as f32 / (self.last_year - self.first_year) as f32;
            theme::lerp(self.area.left()..self.area.right(), fraction)
        }
    }

    fn y(&self, degrees: f64) -> f32 {
        let fraction = (degrees - self.coldest_tick) / (self.hottest_tick - self.coldest_tick);
        theme::lerp(self.area.bottom()..self.area.top(), fraction as f32)
    }

    fn year_at(&self, x: f32) -> i32 {
        let fraction = ((x - self.area.left()) / self.area.width()).clamp(0.0, 1.0);
        self.first_year + (fraction * (self.last_year - self.first_year) as f32).round() as i32
    }

    fn draw_axes(&self, painter: &Painter, units: Units) {
        let area = self.area;
        painter.rect_filled(area, 3, PAPER);
        painter.text(
            area.left_top() - vec2(8.0, 16.0),
            Align2::RIGHT_CENTER,
            units.degree_unit(),
            theme::strong(12.0),
            MUTED,
        );
        let tick_count =
            ((self.hottest_tick - self.coldest_tick) / self.degree_step).round() as usize;
        for i in 0..=tick_count {
            let degrees = self.coldest_tick + i as f64 * self.degree_step;
            let y = self.y(degrees);
            painter.hline(area.x_range(), y, Stroke::new(1.0, LINE));
            painter.text(
                pos2(area.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                (degrees as i32).to_string(),
                theme::sans(11.0),
                MUTED,
            );
        }

        let label_slots = (area.width() / 78.0).floor().max(2.0);
        let step = tick_step(
            ((self.last_year - self.first_year) as f64 / f64::from(label_slots)).max(1.0),
        ) as i32;
        let mut years = vec![self.first_year];
        for year in self.first_year + 1..self.last_year {
            if year.rem_euclid(step) == 0
                && self.x(year) - self.x(*years.last().unwrap()) >= 42.0
                && self.x(self.last_year) - self.x(year) >= 42.0
            {
                years.push(year);
            }
        }
        if self.last_year != self.first_year {
            years.push(self.last_year);
        }
        for year in years {
            let x = self.x(year);
            painter.vline(x, area.top()..=area.bottom() + 4.0, Stroke::new(1.0, LINE));
            painter.text(
                pos2(x, area.bottom() + 7.0),
                Align2::CENTER_TOP,
                year.to_string(),
                theme::sans(11.0),
                MUTED,
            );
        }
    }
}

#[derive(Default)]
struct Inspection {
    hovered: Option<Edition>,
    opened: Option<NaiveDate>,
}

fn plot(ui: &mut Ui, selected: Edition, history: &DayHistory, units: Units) -> Inspection {
    let width = ui.available_width();
    let height = if width >= 620.0 { 222.0 } else { 170.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, height + 50.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return Inspection::default();
    }
    let area = Rect::from_min_max(rect.min + vec2(39.0, 24.0), rect.max - vec2(20.0, 26.0));
    let Some(scale) = PlotScale::new(area, history, units) else {
        return Inspection::default();
    };
    let response = ui.interact(area, ui.id().with("temperature-plot"), Sense::CLICK);
    let hovered_year = response.hover_pos().map(|point| scale.year_at(point.x));
    let hovered = hovered_year.and_then(|year| history.in_year(year));
    let opened = response
        .clicked()
        .then(|| response.interact_pointer_pos())
        .flatten()
        .and_then(|point| history.in_year(scale.year_at(point.x)));

    let painter = ui.painter();
    scale.draw_axes(painter, units);
    let point = |series: &Series, edition: &Edition| {
        pos2(
            scale.x(edition.date.year()),
            scale.y(units.temperature((series.celsius)(edition))),
        )
    };
    let selected_x = scale.x(selected.date.year());
    painter.vline(selected_x, area.y_range(), Stroke::new(1.5, GREEN));
    if let Some(year) = hovered_year.filter(|&year| year != selected.date.year()) {
        painter.vline(scale.x(year), area.y_range(), Stroke::new(1.0, MUTED));
    }

    // Lines connect recorded editions only. The year scale retains the spacing
    // between them; absent years have no markers, values, or click targets.
    for series in [HIGH, LOW] {
        if history.editions.len() > 1 {
            series.draw_line(
                painter,
                history
                    .editions
                    .iter()
                    .rev()
                    .map(|edition| point(&series, edition))
                    .collect(),
            );
        }
        for edition in &history.editions {
            let at = point(&series, edition);
            if series.dashed {
                painter.rect_filled(Rect::from_center_size(at, vec2(4.0, 4.0)), 0, series.color);
            } else {
                painter.circle_filled(at, 2.0, series.color);
            }
        }
        for edition in [Some(selected), hovered].into_iter().flatten() {
            let at = point(&series, &edition);
            let stroke = Stroke::new(1.5, series.color);
            if series.dashed {
                painter.rect(
                    Rect::from_center_size(at, vec2(9.0, 9.0)),
                    1,
                    CARD,
                    stroke,
                    StrokeKind::Inside,
                );
            } else {
                painter.circle(at, 4.6, CARD, stroke);
            }
        }
    }

    if let Some(year) = hovered_year {
        if hovered.is_some() {
            response.on_hover_cursor(CursorIcon::PointingHand);
        } else {
            response.on_hover_text(format!(
                "No {} edition in {year}",
                selected.date.format("%B %-d")
            ));
        }
    }
    Inspection {
        hovered,
        opened: opened.map(|edition| edition.date),
    }
}

// Round up to a readable 1/2/5 step at the scale of the data.
fn tick_step(wanted: f64) -> f64 {
    let magnitude = 10_f64.powf(wanted.log10().floor());
    let scaled = wanted / magnitude;
    magnitude
        * if scaled <= 1.0 {
            1.0
        } else if scaled <= 2.0 {
            2.0
        } else if scaled <= 5.0 {
            5.0
        } else {
            10.0
        }
}
