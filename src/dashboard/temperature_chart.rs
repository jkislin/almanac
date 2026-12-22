//! The year-by-year chart of one calendar day's high and low temperatures.

use crate::{
    archive::{DayHistory, Edition, Units},
    selection::Selection,
    theme::{self, Palette},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    lerp, pos2, vec2, Align, Align2, Color32, CursorIcon, InnerResponse, Layout, Margin, Painter,
    Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
};

/// From this width the plot is taller.
const TALL_PLOT_MIN_WIDTH: f32 = 620.0;
/// From this width the "Back to records" button sits beside the title.
const BACK_BUTTON_BESIDE_TITLE_MIN_WIDTH: f32 = 130.0;

/// One line on the chart. The low is dashed with square markers so the two read apart without color.
struct Series {
    name: &'static str,
    color: Color32,
    celsius: fn(&Edition) -> f64,
    dashed: bool,
}

impl Series {
    /// The daily high and the daily low.
    fn pair(colors: &Palette) -> [Self; 2] {
        [
            Self {
                name: "Daily high",
                color: colors.hot,
                celsius: |edition| edition.weather.high_c,
                dashed: false,
            },
            Self {
                name: "Daily low",
                color: colors.cold,
                celsius: |edition| edition.weather.low_c,
                dashed: true,
            },
        ]
    }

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

/// What the user clicked this frame.
pub struct Clicks {
    /// A year's edition to open.
    pub open_date: Option<NaiveDate>,
    /// The "Back to records" button.
    pub back_to_records: bool,
}

pub fn show(ui: &mut Ui, selection: &Selection, units: Units) -> InnerResponse<Clicks> {
    let colors = theme::colors(ui);
    let [high, low] = Series::pair(colors);
    let width = ui.available_width();
    theme::card(ui)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(width - 34.0);
            ui.label(theme::kicker("YEAR BY YEAR", colors.green));
            let back_to_records = title_row(ui);
            ui.label(theme::text(
                format!(
                    "{} · {} · {} archive editions",
                    selection.place.city,
                    selection.date().format("%B %-d"),
                    selection.history.editions.len()
                ),
                theme::sans(12.0),
                colors.muted,
            ));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().interact_size.y = 20.0;
                high.legend(ui);
                ui.add_space(6.0);
                low.legend(ui);
            });

            let inspected = plot(ui, selection, units, [&high, &low]);
            let reading = inspected.hovered.unwrap_or(selection.edition);
            ui.label(theme::text(
                format!(
                    "{} year: {}  ·  High {}  ·  Low {}",
                    if reading.date == selection.date() {
                        "Selected"
                    } else {
                        "Preview"
                    },
                    reading.date.year(),
                    units.temp(reading.weather.high_c),
                    units.temp(reading.weather.low_c)
                ),
                theme::strong(11.5),
                colors.ink,
            ));
            ui.label(theme::text(
                "Hover for both temperatures. Click a year to open its edition.",
                theme::sans(11.0),
                colors.muted,
            ));
            let date = selection.date();
            if date.month() == 2 && date.day() == 29 {
                ui.label(theme::text(
                    "Only leap years have a February 29 edition.",
                    theme::sans(11.0),
                    colors.muted,
                ));
            }
            Clicks {
                open_date: inspected.opened,
                back_to_records,
            }
        })
}

/// The heading and the "Back to records" button; returns whether the button was clicked.
fn title_row(ui: &mut Ui) -> bool {
    let ink = theme::colors(ui).ink;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 22.0;
        ui.label(theme::text(
            "Temperature history",
            theme::display(27.0),
            ink,
        ));
        let back = |ui: &mut Ui| {
            theme::chip(ui, "Back to records ↑", false)
                .on_hover_text("Return to the date controls and record book")
                .clicked()
        };
        if ui.available_width() >= BACK_BUTTON_BESIDE_TITLE_MIN_WIDTH {
            ui.with_layout(Layout::right_to_left(Align::Center), back)
                .inner
        } else {
            back(ui)
        }
    })
    .inner
}

/// What the pointer is doing over the plot.
#[derive(Default)]
struct Inspection {
    /// The edition under the pointer, if its year has one.
    hovered: Option<Edition>,
    /// The edition clicked this frame.
    opened: Option<NaiveDate>,
}

fn plot(ui: &mut Ui, selection: &Selection, units: Units, series: [&Series; 2]) -> Inspection {
    let colors = theme::colors(ui);
    let history = &selection.history;
    let selected = selection.edition;
    let width = ui.available_width();
    let height = if width >= TALL_PLOT_MIN_WIDTH {
        222.0
    } else {
        170.0
    };
    let (rect, _) = ui.allocate_exact_size(vec2(width, height + 50.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return Inspection::default();
    }
    let area = Rect::from_min_max(rect.min + vec2(39.0, 24.0), rect.max - vec2(20.0, 26.0));
    let scale = PlotScale::new(area, history, units);

    let response = ui.interact(area, ui.id().with("temperature-plot"), Sense::CLICK);
    let hovered_year = response.hover_pos().map(|point| scale.year_at(point.x));
    let hovered = hovered_year.and_then(|year| history.in_year(year));
    let opened = response
        .clicked()
        .then(|| response.interact_pointer_pos())
        .flatten()
        .and_then(|point| history.in_year(scale.year_at(point.x)))
        .map(|edition| edition.date);

    let painter = ui.painter();
    scale.draw_axes(painter, units, colors);
    painter.vline(
        scale.x(selected.date.year()),
        area.y_range(),
        Stroke::new(1.5, colors.green),
    );
    if let Some(year) = hovered_year.filter(|&year| year != selected.date.year()) {
        painter.vline(
            scale.x(year),
            area.y_range(),
            Stroke::new(1.0, colors.muted),
        );
    }
    for series in series {
        draw_series(
            painter,
            &scale,
            series,
            history,
            [Some(selected), hovered],
            units,
            colors,
        );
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
    Inspection { hovered, opened }
}

/// Draws one series: the line, a small marker per edition, and ringed markers for `highlighted` editions.
///
/// Lines connect recorded editions only. The year scale keeps the real spacing between them, and a
/// year without an edition has no marker, value or click target.
fn draw_series(
    painter: &Painter,
    scale: &PlotScale,
    series: &Series,
    history: &DayHistory,
    highlighted: [Option<Edition>; 2],
    units: Units,
    colors: &Palette,
) {
    let point = |edition: &Edition| {
        pos2(
            scale.x(edition.date.year()),
            scale.y(units.temperature((series.celsius)(edition))),
        )
    };
    if history.editions.len() > 1 {
        series.draw_line(painter, history.editions.iter().rev().map(point).collect());
    }
    for edition in &history.editions {
        let at = point(edition);
        if series.dashed {
            painter.rect_filled(Rect::from_center_size(at, vec2(4.0, 4.0)), 0, series.color);
        } else {
            painter.circle_filled(at, 2.0, series.color);
        }
    }
    for edition in highlighted.into_iter().flatten() {
        let at = point(&edition);
        let stroke = Stroke::new(1.5, series.color);
        if series.dashed {
            painter.rect(
                Rect::from_center_size(at, vec2(9.0, 9.0)),
                1,
                colors.card,
                stroke,
                StrokeKind::Inside,
            );
        } else {
            painter.circle(at, 4.6, colors.card, stroke);
        }
    }
}

/// Maps years and temperatures onto the plot area, and draws its axes.
struct PlotScale {
    area: Rect,
    first_year: i32,
    last_year: i32,
    coldest_tick: f64,
    hottest_tick: f64,
    degree_step: f64,
}

impl PlotScale {
    fn new(area: Rect, history: &DayHistory, units: Units) -> Self {
        let low = units.temperature(history.records.lowest_low.weather.low_c);
        let high = units.temperature(history.records.highest_high.weather.high_c);
        let degree_step = tick_step(((high - low) / 5.0).max(1.0));
        let coldest_tick = ((low - degree_step * 0.15) / degree_step).floor() * degree_step;
        let hottest_tick = ((high + degree_step * 0.15) / degree_step).ceil() * degree_step;
        Self {
            area,
            first_year: *history.years.start(),
            last_year: *history.years.end(),
            coldest_tick,
            hottest_tick,
            degree_step,
        }
    }

    fn x(&self, year: i32) -> f32 {
        if self.first_year == self.last_year {
            self.area.center().x
        } else {
            let fraction =
                (year - self.first_year) as f32 / (self.last_year - self.first_year) as f32;
            lerp(self.area.left()..=self.area.right(), fraction)
        }
    }

    fn y(&self, degrees: f64) -> f32 {
        let fraction = (degrees - self.coldest_tick) / (self.hottest_tick - self.coldest_tick);
        lerp(self.area.bottom()..=self.area.top(), fraction as f32)
    }

    /// The year whose column is nearest to screen position `x`.
    fn year_at(&self, x: f32) -> i32 {
        let fraction = ((x - self.area.left()) / self.area.width()).clamp(0.0, 1.0);
        self.first_year + (fraction * (self.last_year - self.first_year) as f32).round() as i32
    }

    fn draw_axes(&self, painter: &Painter, units: Units, colors: &Palette) {
        self.draw_temperature_axis(painter, units, colors);
        self.draw_year_axis(painter, colors);
    }

    /// The plot background, the unit, and a gridline with a label at every tick.
    fn draw_temperature_axis(&self, painter: &Painter, units: Units, colors: &Palette) {
        let area = self.area;
        painter.rect_filled(area, 3, colors.paper);
        painter.text(
            area.left_top() - vec2(8.0, 16.0),
            Align2::RIGHT_CENTER,
            units.degree_unit(),
            theme::strong(12.0),
            colors.muted,
        );
        let tick_count =
            ((self.hottest_tick - self.coldest_tick) / self.degree_step).round() as usize;
        for tick in 0..=tick_count {
            let degrees = self.coldest_tick + tick as f64 * self.degree_step;
            let y = self.y(degrees);
            painter.hline(area.x_range(), y, Stroke::new(1.0, colors.line));
            painter.text(
                pos2(area.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                (degrees as i32).to_string(),
                theme::sans(11.0),
                colors.muted,
            );
        }
    }

    fn draw_year_axis(&self, painter: &Painter, colors: &Palette) {
        for year in self.labelled_years() {
            let x = self.x(year);
            painter.vline(
                x,
                self.area.top()..=self.area.bottom() + 4.0,
                Stroke::new(1.0, colors.line),
            );
            painter.text(
                pos2(x, self.area.bottom() + 7.0),
                Align2::CENTER_TOP,
                year.to_string(),
                theme::sans(11.0),
                colors.muted,
            );
        }
    }

    /// The first and last years plus round-numbered years between, spaced so labels don't touch.
    fn labelled_years(&self) -> Vec<i32> {
        const MIN_LABEL_GAP: f32 = 42.0;
        let label_slots = (self.area.width() / 78.0).floor().max(2.0);
        let wanted_step = (self.last_year - self.first_year) as f64 / f64::from(label_slots);
        let step = tick_step(wanted_step.max(1.0)) as i32;
        let mut years = vec![self.first_year];
        for year in self.first_year + 1..self.last_year {
            let room_before = self.x(year) - self.x(*years.last().unwrap());
            let room_after = self.x(self.last_year) - self.x(year);
            if year.rem_euclid(step) == 0
                && room_before >= MIN_LABEL_GAP
                && room_after >= MIN_LABEL_GAP
            {
                years.push(year);
            }
        }
        if self.last_year != self.first_year {
            years.push(self.last_year);
        }
        years
    }
}

/// A readable 1, 2 or 5 (times a power of ten) step that is at least `wanted`.
fn tick_step(wanted: f64) -> f64 {
    let magnitude = 10_f64.powf(wanted.log10().floor());
    let scaled = wanted / magnitude;
    let multiple = if scaled <= 1.0 {
        1.0
    } else if scaled <= 2.0 {
        2.0
    } else if scaled <= 5.0 {
        5.0
    } else {
        10.0
    };
    magnitude * multiple
}
