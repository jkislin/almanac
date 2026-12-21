//! Display units: the archive stores metric values, and `Units` converts and formats them.

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Units {
    #[default]
    Imperial,
    Metric,
}

impl Units {
    /// A temperature in these units, unrounded.
    pub fn temperature(self, celsius: f64) -> f64 {
        match self {
            Self::Imperial => celsius.mul_add(1.8, 32.0),
            Self::Metric => celsius,
        }
    }

    /// For example "48°F".
    pub fn temp(self, celsius: f64) -> String {
        format!(
            "{}{}",
            self.temperature(celsius).round() as i32,
            self.degree_unit()
        )
    }

    pub fn degree_unit(self) -> &'static str {
        match self {
            Self::Imperial => "°F",
            Self::Metric => "°C",
        }
    }

    /// A temperature *difference* in whole degrees. Unlike `temperature`, it has no 32° offset.
    pub fn temp_difference(self, celsius: f64) -> i32 {
        match self {
            Self::Imperial => (celsius * 1.8).round() as i32,
            Self::Metric => celsius.round() as i32,
        }
    }

    /// For example "0.75 in" or "19.1 mm".
    pub fn precip(self, mm: f64) -> String {
        match self {
            Self::Imperial => format!("{:.2} in", mm / 25.4),
            Self::Metric => format!("{mm:.1} mm"),
        }
    }
}
