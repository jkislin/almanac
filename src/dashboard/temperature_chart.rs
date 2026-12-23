//! The temperature history card and its interactive year-by-year plot.

mod axes;
mod entries;
mod overlays;
#[cfg(test)]
mod tests;

use self::axes::Axes;
use self::entries::Entry;
pub(in crate::dashboard) use self::entries::HistoryEntries;
use self::overlays::ReferenceLines;
pub(crate) use self::overlays::{ChartLayer, ChartOptions};
use super::{HistoryView, LEAP_DAY_NOTE};
use crate::{
    app::Action,
    archive::{CalendarDay, TemperatureKind, Units},
    layout,
    theme::{self, Palette},
    weather_data::{Availability, DailySource, Reading, StationWeather},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    vec2, Color32, CursorIcon, Margin, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
};

/// From this width the back button fits beside the title.
const BACK_BUTTON_BESIDE_TITLE_MIN_WIDTH: f32 = 130.0;
/// Share the selected marker size with the legend so the diagonal outline stays legible.
const FORECAST_DIAMOND_RADIUS: f32 = 5.5;

/// One chart temperature, with a different line and marker style for each kind.
struct Series {
    kind: TemperatureKind,
    name: &'static str,
    color: Color32,
}

impl Series {
    fn new(kind: TemperatureKind, colors: &Palette) -> Self {
        let (name, color) = match kind {
            TemperatureKind::High => ("Daily high", colors.hot),
            TemperatureKind::Low => ("Daily low", colors.cold),
            TemperatureKind::Midpoint => ("Daily midpoint", colors.midpoint),
        };
        Self { kind, name, color }
    }

    fn draw_line(&self, painter: &Painter, points: Vec<Pos2>) {
        let stroke = Stroke::new(1.7_f32, self.color);
        match self.kind {
            TemperatureKind::High => {
                painter.add(Shape::line(points, stroke));
            }
            TemperatureKind::Low => painter.extend(Shape::dashed_line(&points, stroke, 5.5, 3.5)),
            TemperatureKind::Midpoint => {
                painter.extend(Shape::dashed_line(&points, stroke, 13.0, 3.5))
            }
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
            match self.kind {
                TemperatureKind::Low => {
                    painter.rect(
                        Rect::from_center_size(at, vec2(9.0, 9.0)),
                        1,
                        fill,
                        stroke,
                        StrokeKind::Inside,
                    );
                }
                TemperatureKind::High => {
                    painter.circle(at, 4.6, fill, stroke);
                }
                TemperatureKind::Midpoint => triangle_marker(painter, at, 5.5, fill, stroke),
            }
        } else {
            match self.kind {
                TemperatureKind::Low => {
                    painter.rect_filled(Rect::from_center_size(at, vec2(4.0, 4.0)), 0, self.color);
                }
                TemperatureKind::High => {
                    painter.circle_filled(at, 2.0, self.color);
                }
                TemperatureKind::Midpoint => {
                    triangle_marker(painter, at, 3.0, self.color, Stroke::NONE)
                }
            }
        }
    }
}

fn triangle_marker(painter: &Painter, at: Pos2, radius: f32, fill: Color32, stroke: Stroke) {
    painter.add(Shape::convex_polygon(
        vec![
            at + vec2(0.0, -radius),
            at + vec2(radius, radius * 0.6),
            at + vec2(-radius, radius * 0.6),
        ],
        fill,
        stroke,
    ));
}

pub(super) fn show(
    ui: &mut Ui,
    display: &HistoryEntries,
    history: HistoryView<'_>,
    units: Units,
    options: ChartOptions,
    weather: &StationWeather<'_>,
) -> Option<Action> {
    let colors = theme::colors(ui);
    let series: Vec<_> = TemperatureKind::ALL
        .into_iter()
        .filter(|&kind| options.enabled(ChartLayer::Temperature(kind)))
        .map(|kind| Series::new(kind, colors))
        .collect();
    let show_daily = options.enabled(ChartLayer::DailyReadings);
    let lines = ReferenceLines::new(history, options);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(16, 12));
    layout::full_width_frame(ui, frame, |ui| {
        let back_to_top = title_row(ui);
        let archive_count = history.archive.map_or(0, |archive| archive.instance_count);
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
        archive_credits(ui, display, weather);
        let chart_change = overlays::controls(ui, options)
            .map(|(layer, enabled)| Action::SetChartLayer(layer, enabled));
        let plot_pick = if series.is_empty() {
            ui.label("No temperatures selected.");
            None
        } else {
            lines.notices(ui, options);
            let has_visible_forecast = show_daily
                && display.entries().iter().any(|entry| {
                    entry.reading.is_forecast()
                        && series
                            .iter()
                            .any(|series| entry.reading.temperature(series.kind).is_some())
                });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().interact_size.y = 20.0;
                for series in &series {
                    series.legend(ui);
                }
                if has_visible_forecast {
                    forecast_legend(ui, colors);
                }
                lines.legend(ui);
            });
            plot_with_reading(ui, display, units, &series, &lines, show_daily)
        };

        plot_pick
            .map(Action::OpenDate)
            .or(chart_change)
            .or(back_to_top.then_some(Action::ScrollToTop))
    })
    .inner
}

fn archive_credits(ui: &mut Ui, display: &HistoryEntries, weather: &StationWeather<'_>) {
    let station = weather.station;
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
    if let Some(series) = station.threadex {
        ui.label(theme::text(
            format!(
                "Before {}: Saranac Lake Area · From that date: airport",
                series.station_start.format("%B %-d, %Y")
            ),
            theme::sans(11.5),
            theme::colors(ui).muted,
        ));
        match weather.area_availability() {
            Availability::Available if includes(DailySource::ThreadEx) => {
                super::observed::area_source(ui, None)
            }
            Availability::Loading => {
                ui.label("Loading the earlier Saranac Lake Area record…");
            }
            Availability::Unavailable => {
                ui.label("The earlier Saranac Lake Area record is unavailable.");
            }
            Availability::Available => {}
        }
    }
    if weather.history_refresh_failed() {
        ui.label("Couldn’t refresh the daily archive; showing previously downloaded reports.");
    }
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

fn plot_with_reading(
    ui: &mut Ui,
    display: &HistoryEntries,
    units: Units,
    series: &[Series],
    lines: &ReferenceLines,
    show_daily: bool,
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let inspected = show_plot(ui, display, units, series, lines, show_daily);
    if !show_daily {
        return None;
    }
    if let Some(entry) = inspected
        .preview
        .or_else(|| visible_entry(display, display.date().year(), series))
    {
        let reading = entry.reading;
        let mut description = format!(
            "{} year: {}{}",
            if entry.date == display.date() {
                "Selected"
            } else {
                "Preview"
            },
            entry.date.year(),
            if reading.marked() { "*" } else { "" },
        );
        for series in series {
            let kind = series.kind;
            let value = reading
                .temperature(kind)
                .map_or_else(|| "—".to_owned(), |value| units.format_temperature(value));
            description.push_str(&format!("  ·  {} {value}", reading.temperature_label(kind)));
        }
        ui.label(theme::text(description, theme::strong(11.5), colors.ink));
        ui.label(theme::text(
            display.reading_detail(reading),
            theme::sans(11.5),
            colors.muted,
        ));
    }
    ui.label(theme::text(
        "Hover for temperatures. Click a year to open its instance.",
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

fn visible_entry(display: &HistoryEntries, year: i32, series: &[Series]) -> Option<Entry> {
    display.in_year(year).filter(|entry| {
        series
            .iter()
            .any(|series| entry.reading.temperature(series.kind).is_some())
    })
}

fn show_plot(
    ui: &mut Ui,
    display: &HistoryEntries,
    units: Units,
    series: &[Series],
    lines: &ReferenceLines,
    show_daily: bool,
) -> PlotPick {
    let colors = theme::colors(ui);
    let selected_year = display.date().year();
    let daily_values = display
        .entries()
        .iter()
        .filter(|_| show_daily)
        .flat_map(|entry| {
            series
                .iter()
                .filter_map(|series| entry.reading.temperature(series.kind))
        });
    let mut degrees = daily_values.chain(lines.values(series));
    let Some(first) = degrees.next() else {
        ui.label("No temperatures to plot with these settings.");
        return PlotPick::default();
    };
    let (low, high) = degrees.fold((first, first), |(low, high), value| {
        (low.min(value), high.max(value))
    });
    let width = ui.available_width();
    let height = (width * 0.32).clamp(170.0, 265.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height + 50.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return PlotPick::default();
    }
    let area = Rect::from_min_max(rect.min + vec2(39.0, 24.0), rect.max - vec2(20.0, 26.0));
    let axes = Axes::new(
        area,
        display.years(),
        units.convert_temperature(low)..=units.convert_temperature(high),
    );

    if !show_daily {
        axes.draw(ui.painter(), units.degree_unit(), colors);
        lines.paint(ui.painter(), area, &axes, units, series);
        return PlotPick::default();
    }
    let response = ui.interact(area, ui.id().with("temperature-plot"), Sense::CLICK);
    let hovered_year = response.hover_pos().map(|point| axes.year_at(point.x));
    let preview = hovered_year.and_then(|year| visible_entry(display, year, series));
    let open_date = if response.clicked() {
        response
            .interact_pointer_pos()
            .and_then(|point| visible_entry(display, axes.year_at(point.x), series))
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

    if let Some(entry) = preview {
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        if let Some(mm) = entry.reading.precip_mm {
            response.on_hover_text(format!("Precipitation: {}", units.format_precipitation(mm)));
        }
    } else if let Some(year) = hovered_year {
        response.on_hover_text(format!(
            "No {} instance in {year}",
            display.date().format("%B %-d")
        ));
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
            let degrees = entry.reading.temperature(series.kind)?;
            let at = eframe::egui::pos2(
                axes.year_x(entry.date.year()),
                axes.temperature_y(units.convert_temperature(degrees)),
            );
            Some((entry, at))
        })
        .collect();
    // Do not connect the older area record to the airport as if they were one station.
    let handoff =
        points.partition_point(|(entry, _)| entry.reading.source == DailySource::ThreadEx);
    let (area, station) = points.split_at(handoff);
    for segment in [area, station] {
        let observed: Vec<_> = segment
            .iter()
            .filter(|(entry, _)| !entry.reading.is_forecast())
            .map(|(_, at)| *at)
            .collect();
        if observed.len() > 1 {
            series.draw_line(painter, observed);
        }
    }
    for (entry, at) in points {
        series.marker(painter, at, entry.reading, false, marker_fill);
        if highlighted.contains(&Some(entry.date.year())) {
            series.marker(painter, at, entry.reading, true, marker_fill);
        }
    }
}
