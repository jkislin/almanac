//! The temperature history card: the year-by-year plot and the year comparison table.

mod axes;
mod comparison;
#[cfg(test)]
mod tests;

use self::axes::Axes;
use super::LEAP_DAY_NOTE;
use crate::{
    app::Action,
    archive::{Instance, Units},
    catalog::Station,
    layout,
    selection::ArchiveDay,
    theme::{self, Palette},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    pos2, vec2, Align, Color32, CursorIcon, Margin, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui,
};

/// From this width the plot is taller.
const TALL_PLOT_MIN_WIDTH: f32 = 620.0;
/// Keep both the plot and the five-column comparison readable before putting them side by side.
const SIDE_BY_SIDE_MIN_WIDTH: f32 = 900.0;
/// From this width the "Back to top" button sits beside the title.
const BACK_BUTTON_BESIDE_TITLE_MIN_WIDTH: f32 = 130.0;

/// One line on the chart. Dashes and square markers distinguish lows without color.
struct Series {
    name: &'static str,
    color: Color32,
    celsius: fn(&Instance) -> f64,
    dashed: bool,
}

impl Series {
    /// The daily high and the daily low.
    fn pair(colors: &Palette) -> [Self; 2] {
        [
            Self {
                name: "Daily high",
                color: colors.hot,
                celsius: |instance| instance.weather.high_c,
                dashed: false,
            },
            Self {
                name: "Daily low",
                color: colors.cold,
                celsius: |instance| instance.weather.low_c,
                dashed: true,
            },
        ]
    }

    fn draw_line(&self, painter: &Painter, points: Vec<Pos2>) {
        let stroke = Stroke::new(1.7_f32, self.color);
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

pub(super) struct HistoryCredits<'a> {
    pub(super) station: Option<&'a Station>,
    pub(super) refresh_failed: bool,
    pub(super) omitted_forecast: bool,
}

pub(super) fn show(
    ui: &mut Ui,
    selection: &ArchiveDay<'_>,
    units: Units,
    jump_to_chart: bool,
    credits: HistoryCredits<'_>,
) -> Option<Action> {
    let colors = theme::colors(ui);
    let [high, low] = Series::pair(colors);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(16, 12));
    let chart = layout::full_width_frame(ui, frame, |ui| {
        let back_to_top = title_row(ui);
        ui.label(theme::text(
            format!(
                "{} · {} archive instances",
                selection.date().format("%B %-d"),
                selection.history.instances().len()
            ),
            theme::sans(12.0),
            colors.muted,
        ));
        if let Some(station) = credits.station {
            if selection
                .history
                .instances()
                .iter()
                .any(|entry| selection.is_preliminary(entry.date))
            {
                if selection
                    .history
                    .instances()
                    .iter()
                    .any(|entry| !selection.is_preliminary(entry.date))
                {
                    super::observed::archive_source(ui, station);
                }
                super::observed::preliminary_source(ui, station);
            } else {
                super::observed::archive_source(ui, station);
            }
        }
        if credits.refresh_failed {
            ui.label("Couldn’t refresh the daily archive; showing previously downloaded reports.");
        }
        if credits.omitted_forecast {
            ui.label("* The forecast for the selected date is shown above, not plotted as an observation.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            high.legend(ui);
            ui.add_space(6.0);
            low.legend(ui);
        });

        plot_and_comparison(ui, selection, units, [&high, &low])
            .map(Action::OpenDate)
            .or(back_to_top.then_some(Action::ScrollToTop))
    });
    if jump_to_chart {
        chart.response.scroll_to_me(Some(Align::Min));
    }
    chart.inner
}

fn plot_and_comparison(
    ui: &mut Ui,
    selection: &ArchiveDay<'_>,
    units: Units,
    series: [&Series; 2],
) -> Option<NaiveDate> {
    if ui.available_width() >= SIDE_BY_SIDE_MIN_WIDTH {
        layout::columns(ui, &[0.64, 0.36], 16.0, |columns| {
            let plot_pick = plot_with_reading(&mut columns[0], selection, units, series);
            let comparison_pick = comparison::show(&mut columns[1], selection, units);
            comparison_pick.or(plot_pick)
        })
    } else {
        let plot_pick = plot_with_reading(ui, selection, units, series);
        ui.add_space(12.0);
        comparison::show(ui, selection, units).or(plot_pick)
    }
}

fn plot_with_reading(
    ui: &mut Ui,
    selection: &ArchiveDay<'_>,
    units: Units,
    series: [&Series; 2],
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let inspected = show_plot(ui, selection, units, series);
    if let Some(reading) = inspected.preview.or_else(|| selection.instance()) {
        ui.label(theme::text(
            format!(
                "{} year: {}{}  ·  High {}  ·  Low {}",
                if reading.date == selection.date() {
                    "Selected"
                } else {
                    "Preview"
                },
                reading.year(),
                if selection.is_preliminary(reading.date) {
                    "*"
                } else {
                    ""
                },
                units.format_temperature(reading.weather.high_c),
                units.format_temperature(reading.weather.low_c)
            ),
            theme::strong(11.5),
            colors.ink,
        ));
    }
    ui.label(theme::text(
        "Hover for both temperatures. Click a year to open its instance.",
        theme::sans(11.0),
        colors.muted,
    ));
    if selection.calendar_day().is_leap_day() {
        ui.label(theme::text(LEAP_DAY_NOTE, theme::sans(11.0), colors.muted));
    }
    inspected.open_date
}

/// The heading and the "Back to top" button; returns whether the button was clicked.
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
            theme::chip(ui, "Back to top ↑", false)
                .on_hover_text("Return to the date controls and the day's details")
                .clicked()
        };
        if ui.available_width() >= BACK_BUTTON_BESIDE_TITLE_MIN_WIDTH {
            layout::right_to_left(ui, back)
        } else {
            back(ui)
        }
    })
    .inner
}

/// A pointer over a year can preview its weather and click to open it.
#[derive(Default)]
struct PlotPick {
    preview: Option<Instance>,
    open_date: Option<NaiveDate>,
}

fn show_plot(
    ui: &mut Ui,
    selection: &ArchiveDay<'_>,
    units: Units,
    series: [&Series; 2],
) -> PlotPick {
    let colors = theme::colors(ui);
    let history = selection.history;
    let selected = selection.instance();
    let selected_year = selection.date().year();
    let width = ui.available_width();
    let height = if width >= TALL_PLOT_MIN_WIDTH {
        222.0
    } else {
        170.0
    };
    let (rect, _) = ui.allocate_exact_size(vec2(width, height + 50.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return PlotPick::default();
    }
    let area = Rect::from_min_max(rect.min + vec2(39.0, 24.0), rect.max - vec2(20.0, 26.0));
    let low = units.convert_temperature(history.records.lowest_low.weather.low_c);
    let high = units.convert_temperature(history.records.highest_high.weather.high_c);
    let axes = Axes::new(area, history.years(), low..=high);

    let response = ui.interact(area, ui.id().with("temperature-plot"), Sense::CLICK);
    let hovered_year = response.hover_pos().map(|point| axes.year_at(point.x));
    let preview = hovered_year.and_then(|year| history.in_year(year));
    let open_date = if response.clicked() {
        response
            .interact_pointer_pos()
            .and_then(|point| history.in_year(axes.year_at(point.x)))
            .map(|instance| instance.date)
    } else {
        None
    };

    let painter = ui.painter();
    axes.draw(painter, units.degree_unit(), colors);
    if history.years().contains(&selected_year) {
        painter.vline(
            axes.year_x(selected_year),
            area.y_range(),
            Stroke::new(1.5_f32, colors.green),
        );
    }
    if let Some(year) = hovered_year.filter(|&year| year != selected_year) {
        painter.vline(
            axes.year_x(year),
            area.y_range(),
            Stroke::new(1.0_f32, colors.muted),
        );
    }
    for series in series {
        draw_series(
            painter,
            &axes,
            series,
            history.instances(),
            [selected, preview],
            units,
            colors.card,
        );
    }

    if let Some(year) = hovered_year {
        if preview.is_some() {
            response.on_hover_cursor(CursorIcon::PointingHand);
        } else {
            response.on_hover_text(format!(
                "No {} instance in {year}",
                selection.date().format("%B %-d")
            ));
        }
    }
    PlotPick { preview, open_date }
}

/// Draws one series with a marker per instance and rings for the highlighted ones.
///
/// Lines connect recorded instances only. The year scale keeps the real spacing between them, and a
/// year without an instance has no marker, value or click target.
fn draw_series(
    painter: &Painter,
    axes: &Axes,
    series: &Series,
    instances: &[Instance],
    highlighted: [Option<Instance>; 2],
    units: Units,
    marker_fill: Color32,
) {
    let point = |instance: &Instance| {
        pos2(
            axes.year_x(instance.year()),
            axes.temperature_y(units.convert_temperature((series.celsius)(instance))),
        )
    };
    if instances.len() > 1 {
        series.draw_line(painter, instances.iter().rev().map(point).collect());
    }
    for instance in instances {
        let at = point(instance);
        if series.dashed {
            painter.rect_filled(Rect::from_center_size(at, vec2(4.0, 4.0)), 0, series.color);
        } else {
            painter.circle_filled(at, 2.0, series.color);
        }
    }
    for instance in highlighted.into_iter().flatten() {
        let at = point(&instance);
        let stroke = Stroke::new(1.5_f32, series.color);
        if series.dashed {
            painter.rect(
                Rect::from_center_size(at, vec2(9.0, 9.0)),
                1,
                marker_fill,
                stroke,
                StrokeKind::Inside,
            );
        } else {
            painter.circle(at, 4.6, marker_fill, stroke);
        }
    }
}
