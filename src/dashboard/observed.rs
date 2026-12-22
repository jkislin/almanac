//! Separate displays for station observations and completed daily reports.

use crate::{
    archive::Units,
    catalog::{Place, Station},
    layout, theme,
    weather_data::{self, Observation, Status},
};
use chrono::{DateTime, Utc};
use eframe::egui::{Margin, Ui};

pub(super) fn current(
    ui: &mut Ui,
    place: &Place,
    station: &Station,
    units: Units,
    now: DateTime<Utc>,
    report: Status<'_, Observation>,
) {
    let colors = theme::colors(ui);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(16, 12));
    layout::full_width_frame(ui, frame, |ui| {
        ui.label(theme::text(
            "Latest observation",
            theme::display(25.0),
            colors.ink,
        ));
        match report {
            Status::Ready {
                value,
                refresh_failed,
            } => {
                ui.label(theme::text(
                    units.format_temperature(value.temperature_c),
                    theme::display(32.0),
                    colors.ink,
                ));
                let reported_at = place.local_time(value.reported_at);
                ui.label(theme::text(
                    format!("Observed {}", reported_at.format("%b %-d, %-I:%M %p %Z")),
                    theme::sans(12.0),
                    colors.muted,
                ));
                if now - value.reported_at > chrono::TimeDelta::hours(2) {
                    ui.label(theme::text(
                        "This observation is more than two hours old.",
                        theme::sans(12.0),
                        colors.hot,
                    ));
                }
                if refresh_failed {
                    ui.label(theme::text(
                        "Couldn’t refresh; showing the last received observation.",
                        theme::sans(12.0),
                        colors.hot,
                    ));
                }
            }
            Status::Loading => {
                ui.label("Loading the latest station temperature…");
            }
            Status::Unavailable => {
                ui.label("The latest station temperature is unavailable.");
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                "NWS station observations",
                weather_data::observation_url(station),
            );
            ui.label(theme::text(
                format!("· {} ({})", station.name, station.nws_id),
                theme::sans(12.0),
                colors.muted,
            ));
        });
    });
}

pub(super) fn daily_notice(ui: &mut Ui, heading: &str, message: &str) {
    let colors = theme::colors(ui);
    let frame = theme::card(ui).inner_margin(Margin::symmetric(16, 12));
    layout::full_width_frame(ui, frame, |ui| {
        ui.label(theme::text(heading, theme::display(25.0), colors.ink));
        ui.label(theme::text(message, theme::sans(13.0), colors.muted));
    });
}

pub(super) fn archive_source(ui: &mut Ui, station: &Station) {
    let colors = theme::colors(ui);
    ui.horizontal_wrapped(|ui| {
        ui.hyperlink_to("NOAA/NCEI GHCN-Daily", "https://doi.org/10.7289/V5D21VHZ");
        ui.label(theme::text(
            format!("· {} ({})", station.name, station.ghcn_id),
            theme::sans(12.0),
            colors.muted,
        ));
    });
}
