//! The temperature history card: the year-by-year plot and the year comparison table.

mod axes;
mod comparison;
mod entries;
mod overlays;
#[cfg(test)]
mod tests;

use self::axes::Axes;
use self::entries::Entry;
pub(in crate::dashboard) use self::entries::HistoryEntries;
use self::overlays::ReferenceLines;
pub(crate) use self::overlays::{Overlay, Overlays};
use super::day_reading::Reading;
use super::LEAP_DAY_NOTE;
use crate::{
    app::Action,
    archive::{CalendarDay, DailySource, Units},
    catalog::Station,
    layout,
    selection::ArchiveDay,
    theme::{self, Palette},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    vec2, Color32, CursorIcon, Margin, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
};

/// From this width the plot is taller.
const TALL_PLOT_MIN_WIDTH: f32 = 620.0;
/// Keep both the plot and the five-column comparison readable before putting them side by side.
const SIDE_BY_SIDE_MIN_WIDTH: f32 = 900.0;
/// From this width the back button fits beside the title.
const BACK_BUTTON_BESIDE_TITLE_MIN_WIDTH: f32 = 130.0;
/// Share the selected marker size with the legend so the diagonal outline stays legible.
const FORECAST_DIAMOND_RADIUS: f32 = 5.5;

/// One line on the chart. Dashes and square markers distinguish lows without color.
struct Series {
    name: &'static str,
    color: Color32,
    celsius: fn(Reading) -> Option<f64>,
    dashed: bool,
}

impl Series {
    /// The daily high and the daily low.
    fn pair(colors: &Palette) -> [Self; 2] {
        [
            Self {
                name: "Daily high",
                color: colors.hot,
                celsius: |reading| reading.high_c,
                dashed: false,
            },
            Self {
                name: "Daily low",
                color: colors.cold,
                celsius: |reading| reading.low_c,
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

    fn marker(
        &self,
        painter: &Painter,
        at: Pos2,
        reading: Reading,
        highlighted: bool,
        fill: Color32,
    ) {
        if reading.is_forecast() {
            let radius = if highlighted {
                FORECAST_DIAMOND_RADIUS
            } else {
                4.0
            };
            forecast_diamond(painter, at, radius, self.color, fill);
        } else if highlighted {
            let stroke = Stroke::new(1.5_f32, self.color);
            if self.dashed {
                painter.rect(
                    Rect::from_center_size(at, vec2(9.0, 9.0)),
                    1,
                    fill,
                    stroke,
                    StrokeKind::Inside,
                );
            } else {
                painter.circle(at, 4.6, fill, stroke);
            }
        } else if self.dashed {
            painter.rect_filled(Rect::from_center_size(at, vec2(4.0, 4.0)), 0, self.color);
        } else {
            painter.circle_filled(at, 2.0, self.color);
        }
    }
}

pub(super) struct HistoryCredits<'a> {
    pub(super) station: Option<&'a Station>,
    pub(super) refresh_failed: bool,
}

pub(super) fn show(
    ui: &mut Ui,
    display: &HistoryEntries,
    archive: Option<&ArchiveDay<'_>>,
    units: Units,
    overlays: Overlays,
    credits: HistoryCredits<'_>,
) -> Option<Action> {
    let colors = theme::colors(ui);
    let [high, low] = Series::pair(colors);
    let lines = ReferenceLines::new(display, [&high, &low], overlays);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(16, 12));
    layout::full_width_frame(ui, frame, |ui| {
        let back_to_top = title_row(ui);
        let archive_count = archive.map_or(0, |day| day.history.instances().len());
        let forecast_count = display
            .entries()
            .iter()
            .filter(|entry| entry.reading.is_forecast())
            .count();
        let forecast_note = match forecast_count {
            0 => String::new(),
            1 => " · 1 forecast".to_owned(),
            count => format!(" · {count} forecasts"),
        };
        ui.label(theme::text(
            format!(
                "{} · {archive_count} archive instances{forecast_note}",
                display.date().format("%B %-d"),
            ),
            theme::sans(12.0),
            colors.muted,
        ));
        if let Some(station) = credits.station {
            let includes = |source| {
                display
                    .entries()
                    .iter()
                    .any(|entry| entry.reading.source == source)
            };
            if includes(DailySource::Noaa) {
                super::observed::archive_source(ui, station);
            }
            if includes(DailySource::Acis) {
                super::observed::preliminary_source(ui, station);
            }
        }
        if credits.refresh_failed {
            ui.label("Couldn’t refresh the daily archive; showing previously downloaded reports.");
        }
        let overlay_change = overlays::controls(ui, overlays)
            .map(|(overlay, enabled)| Action::SetHistoryOverlay(overlay, enabled));
        if lines.no_baseline(overlays) {
            ui.label("No 1991–2020 observations for this calendar day.");
        }
        if lines.no_rolling_average(overlays) {
            ui.label(
                "A rolling average needs at least three observed years in a five-year window.",
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            high.legend(ui);
            ui.add_space(6.0);
            low.legend(ui);
            if forecast_count != 0 {
                ui.add_space(6.0);
                forecast_legend(ui, colors);
            }
            lines.legend(ui);
        });

        let average_high = archive
            .and_then(|day| day.history.baseline)
            .map(|baseline| baseline.high.average_c);
        plot_and_comparison(ui, display, units, [&high, &low], &lines, average_high)
            .map(Action::OpenDate)
            .or(overlay_change)
            .or(back_to_top.then_some(Action::ScrollToTop))
    })
    .inner
}

fn forecast_legend(ui: &mut Ui, colors: &Palette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (rect, _) = ui.allocate_exact_size(vec2(16.0, 15.0), Sense::hover());
        forecast_diamond(
            ui.painter(),
            rect.center(),
            FORECAST_DIAMOND_RADIUS,
            colors.ink,
            colors.card,
        );
        ui.label(theme::text("Forecast*", theme::strong(11.5), colors.muted))
            .on_hover_text(
                "Forecasts are plotted for context but are not observations or record values.",
            );
    });
}

fn forecast_diamond(painter: &Painter, at: Pos2, radius: f32, outline: Color32, fill: Color32) {
    let points = [
        at - vec2(radius, 0.0),
        at - vec2(0.0, radius),
        at + vec2(radius, 0.0),
        at + vec2(0.0, radius),
    ];
    painter.add(Shape::convex_polygon(
        points.to_vec(),
        fill,
        Stroke::new(1.5_f32, outline),
    ));
}

fn plot_and_comparison(
    ui: &mut Ui,
    display: &HistoryEntries,
    units: Units,
    series: [&Series; 2],
    lines: &ReferenceLines,
    average_high: Option<f64>,
) -> Option<NaiveDate> {
    if ui.available_width() >= SIDE_BY_SIDE_MIN_WIDTH {
        layout::columns(ui, &[0.64, 0.36], 16.0, |columns| {
            let plot_pick = plot_with_reading(&mut columns[0], display, units, series, lines);
            let comparison_pick = comparison::show(&mut columns[1], display, units, average_high);
            comparison_pick.or(plot_pick)
        })
    } else {
        let plot_pick = plot_with_reading(ui, display, units, series, lines);
        ui.add_space(12.0);
        comparison::show(ui, display, units, average_high).or(plot_pick)
    }
}

fn plot_with_reading(
    ui: &mut Ui,
    display: &HistoryEntries,
    units: Units,
    series: [&Series; 2],
    lines: &ReferenceLines,
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let inspected = show_plot(ui, display, units, series, lines);
    if let Some(entry) = inspected
        .preview
        .or_else(|| display.in_year(display.date().year()))
    {
        let reading = entry.reading;
        let display_value = |value: Option<f64>| {
            value.map_or_else(|| "—".to_owned(), |value| units.format_temperature(value))
        };
        ui.label(theme::text(
            format!(
                "{} year: {}{}  ·  High {}  ·  {} {}",
                if entry.date == display.date() {
                    "Selected"
                } else {
                    "Preview"
                },
                entry.date.year(),
                if reading.marked() { "*" } else { "" },
                display_value(reading.high_c),
                reading.low_label(),
                display_value(reading.low_c),
            ),
            theme::strong(11.5),
            colors.ink,
        ));
        if reading.source != DailySource::Automatic {
            ui.label(theme::text(
                reading.day_type(),
                theme::sans(11.5),
                colors.muted,
            ));
        }
    }
    ui.label(theme::text(
        "Hover for both temperatures. Click a year to open its instance.",
        theme::sans(11.0),
        colors.muted,
    ));
    if CalendarDay::from(display.date()).is_leap_day() {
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
    preview: Option<Entry>,
    open_date: Option<NaiveDate>,
}

fn show_plot(
    ui: &mut Ui,
    display: &HistoryEntries,
    units: Units,
    series: [&Series; 2],
    lines: &ReferenceLines,
) -> PlotPick {
    let colors = theme::colors(ui);
    let selected_year = display.date().year();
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
    let degrees = display
        .entries()
        .iter()
        .flat_map(|entry| [entry.reading.high_c, entry.reading.low_c])
        .flatten();
    let (low, high) = degrees.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
        (low.min(value), high.max(value))
    });
    let axes = Axes::new(
        area,
        display.years(),
        units.convert_temperature(low)..=units.convert_temperature(high),
    );

    let response = ui.interact(area, ui.id().with("temperature-plot"), Sense::CLICK);
    let hovered_year = response.hover_pos().map(|point| axes.year_at(point.x));
    let preview = hovered_year.and_then(|year| display.in_year(year));
    let open_date = if response.clicked() {
        response
            .interact_pointer_pos()
            .and_then(|point| display.in_year(axes.year_at(point.x)))
            .map(|entry| entry.date)
    } else {
        None
    };

    let painter = ui.painter();
    axes.draw(painter, units.degree_unit(), colors);
    if display.years().contains(&selected_year) {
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
            display.entries(),
            [Some(selected_year), hovered_year],
            units,
            colors.card,
        );
    }
    lines.paint(painter, area, &axes, units, series);

    if let Some(year) = hovered_year {
        if preview.is_some() {
            response.on_hover_cursor(CursorIcon::PointingHand);
        } else {
            response.on_hover_text(format!(
                "No {} instance in {year}",
                display.date().format("%B %-d")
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
    entries: &[Entry],
    highlighted: [Option<i32>; 2],
    units: Units,
    marker_fill: Color32,
) {
    let points: Vec<_> = entries
        .iter()
        .rev()
        .filter_map(|entry| {
            let degrees = (series.celsius)(entry.reading)?;
            let at = eframe::egui::pos2(
                axes.year_x(entry.date.year()),
                axes.temperature_y(units.convert_temperature(degrees)),
            );
            Some((entry, at))
        })
        .collect();
    let observed: Vec<_> = points
        .iter()
        .filter(|(entry, _)| !entry.reading.is_forecast())
        .map(|(_, at)| *at)
        .collect();
    if observed.len() > 1 {
        series.draw_line(painter, observed);
    }
    for (entry, at) in points {
        series.marker(painter, at, entry.reading, false, marker_fill);
        if highlighted.contains(&Some(entry.date.year())) {
            series.marker(painter, at, entry.reading, true, marker_fill);
        }
    }
}
