//! Separate displays for station observations and completed daily reports.

use crate::{
    archive::Units,
    catalog::{Place, Station},
    layout, theme,
    weather_data::{
        self, ArchivedForecast, AreaReport, DailySource, Observation, PointForecast, Status,
    },
};
use chrono::{DateTime, Utc};
use eframe::egui::{ComboBox, Margin, Ui};

pub(super) fn source_picker(
    ui: &mut Ui,
    sources: impl Iterator<Item = DailySource> + Clone,
    current: DailySource,
) -> Option<DailySource> {
    // Hide the picker unless there are at least two alternatives.
    sources.clone().nth(1)?;
    let shown = if sources.clone().any(|source| source == current) {
        current
    } else {
        DailySource::Automatic
    };
    let mut picked = shown;
    ui.horizontal_wrapped(|ui| {
        ui.label("Daily temperatures source");
        ComboBox::from_id_salt("daily-temperatures-source")
            .selected_text(shown.label())
            .show_ui(ui, |ui| {
                for source in std::iter::once(DailySource::Automatic).chain(sources) {
                    ui.selectable_value(&mut picked, source, source.label());
                }
            });
    });
    (picked != shown).then_some(picked)
}

pub(super) fn forecast_source(
    ui: &mut Ui,
    place: &Place,
    station: &Station,
    forecast: &PointForecast,
) {
    let updated = |issued_at| {
        place
            .local_time(issued_at)
            .format("%b %-d, %-I:%M %p %Z")
            .to_string()
    };
    let time = match (forecast.high, forecast.overnight_low) {
        (Some(high), Some(low)) if high.issued_at != low.issued_at => format!(
            "Daytime high updated {}. Overnight low updated {}.",
            updated(high.issued_at),
            updated(low.issued_at),
        ),
        (Some(value), _) | (_, Some(value)) => format!("Updated {}", updated(value.issued_at)),
        (None, None) => return,
    };
    forecast_credit(
        ui,
        "* NWS forecast",
        &weather_data::forecast_url(station),
        &format!("Near {} ({})", station.name, station.nws_id),
        &time,
    );
}

pub(super) fn archived_forecast_source(
    ui: &mut Ui,
    place: &Place,
    station: &Station,
    forecast: &ArchivedForecast,
) {
    forecast_credit(
        ui,
        "* Archived forecast (GFS MOS via Iowa State IEM)",
        &forecast.source_url,
        &format!("{} ({})", station.name, station.nws_id),
        &format!(
            "NOAA/NWS model run {}",
            place
                .local_time(forecast.run)
                .format("%b %-d, %-I:%M %p %Z")
        ),
    );
}

fn forecast_credit(ui: &mut Ui, title: &str, url: &str, station: &str, time: &str) {
    let colors = theme::colors(ui);
    ui.horizontal_wrapped(|ui| {
        ui.hyperlink_to(
            theme::text(title, theme::strong(11.5), colors.ink),
            url,
        )
        .on_hover_text(time);
        ui.label(theme::text(
            format!("· {station}"),
            theme::sans(11.5),
            colors.muted,
        ));
    });
}

pub(super) fn current(
    ui: &mut Ui,
    place: &Place,
    station: &Station,
    units: Units,
    now: DateTime<Utc>,
    report: Status<'_, Observation>,
) {
    ui.add_space(8.0);
    ui.painter().hline(
        ui.available_rect_before_wrap().x_range(),
        ui.cursor().top(),
        eframe::egui::Stroke::new(1.0_f32, theme::ON_FOREST_MUTED.gamma_multiply(0.35)),
    );
    ui.add_space(5.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::text(
            "Latest observation",
            theme::strong(12.0),
            theme::ON_FOREST,
        ));
        match report {
            Status::Ready {
                value,
                refresh_failed,
            } => {
                ui.label(theme::text(
                    units.format_temperature(value.temperature_c),
                    theme::strong(16.0),
                    theme::ON_FOREST,
                ));
                let reported_at = place.local_time(value.reported_at);
                ui.label(theme::text(
                    format!("Observed {}", reported_at.format("%b %-d, %-I:%M %p %Z")),
                    theme::sans(11.5),
                    theme::ON_FOREST_MUTED,
                ));
                if now - value.reported_at > chrono::TimeDelta::hours(2) {
                    ui.label(theme::text(
                        "This observation is more than two hours old.",
                        theme::sans(12.0),
                        theme::ON_FOREST_MUTED,
                    ));
                }
                if refresh_failed {
                    ui.label(theme::text(
                        "Couldn’t refresh; showing the last received observation.",
                        theme::sans(12.0),
                        theme::ON_FOREST_MUTED,
                    ));
                }
            }
            Status::Loading => {
                ui.label(theme::text(
                    "Loading the latest station temperature…",
                    theme::sans(11.5),
                    theme::ON_FOREST_MUTED,
                ));
            }
            Status::Unavailable => {
                ui.label(theme::text(
                    "The latest station temperature is unavailable.",
                    theme::sans(11.5),
                    theme::ON_FOREST_MUTED,
                ));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.hyperlink_to(
            theme::text(
                "NWS station observations",
                theme::sans(11.5),
                theme::ON_FOREST,
            ),
            weather_data::observation_url(station),
        );
        ui.label(theme::text(
            format!("· {} ({})", station.name, station.nws_id),
            theme::sans(11.5),
            theme::ON_FOREST_MUTED,
        ));
    });
}

pub(super) fn history_notice(ui: &mut Ui, heading: &str, message: &str) {
    let colors = theme::colors(ui);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(16, 12));
    layout::full_width_frame(ui, frame, |ui| {
        ui.label(theme::text(heading, theme::display(25.0), colors.ink));
        ui.label(theme::text(message, theme::sans(13.0), colors.muted));
    });
}

pub(super) fn archive_source(ui: &mut Ui, station: &Station) {
    station_credit(
        ui,
        "NOAA/NCEI GHCN-Daily",
        "https://doi.org/10.7289/V5D21VHZ",
        &format!("{} ({})", station.name, station.ghcn_id),
    );
}

pub(super) fn preliminary_source(ui: &mut Ui, station: &Station) {
    station_credit(
        ui,
        "RCC ACIS / NOAA NOWData",
        "https://www.weather.gov/climateservices/nowdatafaq",
        &format!("{} ({})", station.name, station.ghcn_id),
    );
    ui.label("* Preliminary station observation; may be revised.");
}

pub(super) fn area_source(ui: &mut Ui, report: Option<&AreaReport>) {
    let sites = report
        .into_iter()
        .flat_map(AreaReport::temperature_sites)
        .collect::<Vec<_>>()
        .join(" / ");
    let sites = if sites.is_empty() {
        "Historical area stations, not the airport"
    } else {
        &sites
    };
    station_credit(
        ui,
        "Saranac Lake Area (ThreadEx)",
        "https://threadex.rcc-acis.org/",
        sites,
    );
}

fn station_credit(ui: &mut Ui, source: &str, link: &str, site: &str) {
    let colors = theme::colors(ui);
    ui.horizontal_wrapped(|ui| {
        ui.hyperlink_to(source, link);
        ui.label(theme::text(
            format!("· {site}"),
            theme::sans(12.0),
            colors.muted,
        ));
    });
}
