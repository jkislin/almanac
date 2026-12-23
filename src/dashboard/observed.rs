//! Separate displays for station observations and completed daily reports.

use super::day_reading::Reading;
use crate::{
    archive::{DailySource, Units, Weather},
    catalog::{Place, Station},
    layout, theme,
    weather_data::{self, ArchivedForecast, DailyReports, Observation, PointForecast, Status},
};
use chrono::{DateTime, NaiveDate, Utc};
use eframe::egui::{ComboBox, Margin, Ui};

#[derive(Clone, Copy)]
pub(super) enum DailyReading<'a> {
    Observed {
        weather: Weather,
        source: DailySource,
    },
    Forecast(PointForecast),
    ArchivedForecast(&'a ArchivedForecast),
}

impl DailyReading<'_> {
    pub(super) fn temperatures(self) -> Reading {
        match self {
            Self::Observed { weather, source } => Reading::observed(weather, source),
            Self::Forecast(forecast) => Reading {
                high_c: forecast.day.high_c,
                low_c: forecast.day.overnight_low_c,
                source: DailySource::Forecast,
                precip_mm: None,
            },
            Self::ArchivedForecast(day) => Reading {
                high_c: day.high_c,
                low_c: day.morning_low_c,
                source: DailySource::ArchivedForecast,
                precip_mm: None,
            },
        }
    }
}

pub(super) struct DaySources<'a> {
    noaa: Option<Weather>,
    acis: Option<Weather>,
    forecast: Option<PointForecast>,
    archived_forecast: Option<&'a ArchivedForecast>,
}

impl<'a> DaySources<'a> {
    pub(super) fn new(
        date: NaiveDate,
        today: NaiveDate,
        reports: DailyReports<'_>,
        forecast: Option<PointForecast>,
        archived_forecast: Option<&'a ArchivedForecast>,
    ) -> Self {
        Self {
            noaa: (date < today)
                .then(|| reports.noaa?.get(&date).copied())
                .flatten(),
            acis: (date < today)
                .then(|| reports.acis?.get(&date).copied())
                .flatten(),
            forecast,
            archived_forecast: archived_forecast
                .filter(|forecast| date < today && forecast.date == date),
        }
    }

    fn get(&self, source: DailySource) -> Option<DailyReading<'a>> {
        match source {
            DailySource::Automatic => None,
            DailySource::Noaa => self
                .noaa
                .map(|weather| DailyReading::Observed { weather, source }),
            DailySource::Acis => self
                .acis
                .map(|weather| DailyReading::Observed { weather, source }),
            DailySource::Forecast => self.forecast.map(DailyReading::Forecast),
            DailySource::ArchivedForecast => {
                self.archived_forecast.map(DailyReading::ArchivedForecast)
            }
        }
    }

    pub(super) fn choose(&self, source: DailySource) -> Option<DailyReading<'a>> {
        self.get(source)
            .or_else(|| SOURCE_ORDER.into_iter().find_map(|source| self.get(source)))
    }
}

const SOURCE_ORDER: [DailySource; 4] = [
    DailySource::Noaa,
    DailySource::Acis,
    DailySource::Forecast,
    DailySource::ArchivedForecast,
];

pub(super) fn source_picker(
    ui: &mut Ui,
    sources: &DaySources<'_>,
    current: DailySource,
) -> Option<DailySource> {
    let available = || {
        SOURCE_ORDER
            .into_iter()
            .filter(|&source| sources.get(source).is_some())
    };
    if available().count() < 2 {
        return None;
    }
    let shown = if sources.get(current).is_some() {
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
                for source in std::iter::once(DailySource::Automatic).chain(available()) {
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
    let updated = format!(
        "Updated {}",
        place
            .local_time(forecast.issued_at)
            .format("%b %-d, %-I:%M %p %Z")
    );
    let time = if let Some(earlier) = forecast.earlier_issue {
        format!(
            "{updated}. One temperature is from the earlier {} forecast.",
            place.local_time(earlier).format("%b %-d, %-I:%M %p %Z")
        )
    } else {
        updated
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
    ui.horizontal_wrapped(|ui| {
        ui.hyperlink_to(
            theme::text(title, theme::strong(11.5), theme::ON_FOREST),
            url,
        )
        .on_hover_text(time);
        ui.label(theme::text(
            format!("· {station}"),
            theme::sans(11.5),
            theme::ON_FOREST_MUTED,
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

pub(super) fn daily_notice(ui: &mut Ui, heading: &str, message: &str) {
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
