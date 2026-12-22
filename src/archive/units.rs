//! Display units: the archive stores metric values, and `Units` converts and formats them.

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Units {
    #[default]
    Imperial,
    Metric,
}

impl Units {
    /// A temperature in these units, unrounded.
    pub(crate) fn convert_temperature(self, celsius: f64) -> f64 {
        match self {
            Self::Imperial => celsius.mul_add(1.8, 32.0),
            Self::Metric => celsius,
        }
    }

    /// For example "48°F".
    pub(crate) fn format_temperature(self, celsius: f64) -> String {
        format!(
            "{}{}",
            self.convert_temperature(celsius).round() as i32,
            self.degree_unit()
        )
    }

    pub(crate) fn degree_unit(self) -> &'static str {
        match self {
            Self::Imperial => "°F",
            Self::Metric => "°C",
        }
    }

    /// A temperature difference in whole degrees, with no Fahrenheit offset.
    pub(crate) fn round_temperature_difference(self, celsius: f64) -> i32 {
        match self {
            Self::Imperial => (celsius * 1.8).round() as i32,
            Self::Metric => celsius.round() as i32,
        }
    }

    /// For example "0.75 in" or "19.1 mm". An unreported amount is a dash.
    pub(crate) fn format_precipitation(self, mm: Option<f64>) -> String {
        let Some(mm) = mm else {
            return "—".to_owned();
        };
        match self {
            Self::Imperial => format!("{:.2} in", mm / 25.4),
            Self::Metric => format!("{mm:.1} mm"),
        }
    }
}
