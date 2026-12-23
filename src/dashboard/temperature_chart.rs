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
    archive::{Resolution, TemperatureKind, Units},
    layout,
    theme::{self, Palette},
    weather_data::{Availability, DailySource, StationWeather},
};
use chrono::NaiveDate;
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
    color: Color32,
}

impl Series {
    fn new(kind: TemperatureKind, colors: &Palette) -> Self {
        let color = match kind {
            TemperatureKind::High => colors.hot,
            TemperatureKind::Low => colors.cold,
            TemperatureKind::Midpoint => colors.midpoint,
        };
        Self { kind, color }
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

    fn legend(&self, ui: &mut Ui, resolution: Resolution) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let (rect, _) = ui.allocate_exact_size(vec2(21.0, 12.0), Sense::hover());
            self.draw_line(ui.painter(), vec![rect.left_center(), rect.right_center()]);
            let name = match resolution {
                Resolution::Day => format!("Daily {}", self.kind.label().to_lowercase()),
                _ => format!("Average {}", self.kind.label().to_lowercase()),
            };
            ui.label(theme::text(name, theme::strong(11.5), self.color));
        });
    }

    fn marker(
        &self,
        painter: &Painter,
        at: Pos2,
        forecast: bool,
        highlighted: bool,
        fill: Color32,
    ) {
        if forecast {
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
    let resolution = display.resolution();
    let show_readings = options.enabled(ChartLayer::PeriodReadings);
    let lines = ReferenceLines::new(history, options);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(16, 12));
    layout::full_width_frame(ui, frame, |ui| {
        let back_to_top = title_row(ui, resolution);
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
        let count_label = match resolution {
            Resolution::Day => format!("{archive_count} archive instances{forecast_note}"),
            _ => {
                let unit = resolution.period_name();
                let plural = if archive_count == 1 { "" } else { "s" };
                format!("{archive_count} finished {unit}{plural}")
            }
        };
        ui.label(theme::text(
            format!("{} · {count_label}", display.period_label()),
            theme::sans(12.0),
            colors.muted,
        ));
        archive_credits(ui, display, weather);
        let chart_change = overlays::controls(ui, options, resolution)
            .map(|(layer, enabled)| Action::SetChartLayer(layer, enabled));
        let plot_pick = if series.is_empty() {
            ui.label("No temperatures selected.");
            None
        } else {
            lines.notices(ui, options, resolution);
            let has_visible_forecast = show_readings
                && display.entries().iter().any(|entry| {
                    entry.reading.is_forecast()
                        && series
                            .iter()
                            .any(|series| entry.reading.temperature(series.kind).is_some())
                });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().interact_size.y = 20.0;
                for series in &series {
                    series.legend(ui, resolution);
                }
                if has_visible_forecast {
                    forecast_legend(ui, colors);
                }
                lines.legend(ui, resolution);
            });
            plot_with_reading(ui, display, units, &series, &lines, show_readings)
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
            .any(|entry| entry.includes_source(source))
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
    show_readings: bool,
) -> Option<NaiveDate> {
    let colors = theme::colors(ui);
    let inspected = show_plot(ui, display, units, series, lines, show_readings);
    if !show_readings {
        return None;
    }
    if let Some(entry) = inspected
        .preview
        .or_else(|| visible_entry(display, display.selected_year(), series))
    {
        let reading = entry.reading;
        let mut description = format!(
            "{} year: {}{}",
            if entry.year() == display.selected_year() {
                "Selected"
            } else {
                "Preview"
            },
            entry.year(),
            if entry.marked() { "*" } else { "" },
        );
        for series in series {
            let kind = series.kind;
            let value = reading
                .temperature(kind)
                .map_or_else(|| "—".to_owned(), |value| units.format_temperature(value));
            let label = display.resolution().temperature_label(reading, kind);
            description.push_str(&format!("  ·  {label} {value}"));
        }
        ui.label(theme::text(description, theme::strong(11.5), colors.ink));
        ui.label(theme::text(
            display.reading_detail(entry),
            theme::sans(11.5),
            colors.muted,
        ));
    }
    ui.label(theme::text(
        "Hover for temperatures. Click a year to open its instance.",
        theme::sans(11.0),
        colors.muted,
    ));
    if display.is_leap_day() {
        ui.label(theme::text(LEAP_DAY_NOTE, theme::sans(11.0), colors.muted));
    }
    inspected.open_date
}

/// The heading and the "Back to top" button; returns whether the button was clicked.
fn title_row(ui: &mut Ui, resolution: Resolution) -> bool {
    let ink = theme::colors(ui).ink;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 22.0;
        ui.label(theme::text(
            resolution.history_title(),
            theme::display(27.0),
            ink,
        ));
        let back = |ui: &mut Ui| {
            theme::chip(ui, "Back to top ↑", false)
                .on_hover_text("Return to the date controls and comparison card")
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
    show_readings: bool,
) -> PlotPick {
    let colors = theme::colors(ui);
    let selected_year = display.selected_year();
    let daily_values = display
        .entries()
        .iter()
        .filter(|_| show_readings)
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

    if !show_readings {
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
            .map(Entry::date)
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
            let resolution = display.resolution();
            let label = match resolution {
                Resolution::Day => "Precipitation".to_owned(),
                _ => format!("{} precipitation total", resolution.adjective()),
            };
            response.on_hover_text(format!("{label}: {}", units.format_precipitation(mm)));
        }
    } else if let Some(year) = hovered_year {
        response.on_hover_text(format!("No {} instance in {year}", display.period_label()));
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
                axes.year_x(entry.year()),
                axes.temperature_y(units.convert_temperature(degrees)),
            );
            Some((entry, at))
        })
        .collect();
    // Don't connect distinct sites across the Saranac Lake handoff. A week can straddle it.
    let observed: Vec<_> = points
        .iter()
        .filter(|(entry, _)| !entry.reading.is_forecast())
        .collect();
    for segment in observed.chunk_by(|(left, _), (right, _)| left.site() == right.site()) {
        let observed: Vec<_> = segment.iter().map(|(_, at)| *at).collect();
        if observed.len() > 1 {
            series.draw_line(painter, observed);
        }
    }
    for (entry, at) in points {
        series.marker(painter, at, entry.reading.is_forecast(), false, marker_fill);
        if highlighted.contains(&Some(entry.year())) {
            series.marker(painter, at, entry.reading.is_forecast(), true, marker_fill);
        }
    }
}
