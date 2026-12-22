//! The temperature scale shared by a range track and the markers on it.

use crate::archive::TemperatureBaseline;
use eframe::egui::{lerp, pos2, Color32, Mesh, Painter, Rect, Shape};

#[cfg(test)]
mod tests;

const ICY_BLUE: Color32 = Color32::from_rgb(41, 104, 181);
const TURQUOISE: Color32 = Color32::from_rgb(50, 201, 194);
const GREEN: Color32 = Color32::from_rgb(101, 179, 111);
const YELLOW: Color32 = Color32::from_rgb(243, 212, 87);
const ORANGE: Color32 = Color32::from_rgb(239, 131, 62);
const BLOOD_RED: Color32 = Color32::from_rgb(170, 38, 53);

pub(super) struct RangeScale {
    lowest: f64,
    highest: f64,
}

impl RangeScale {
    pub(super) fn new(lowest: f64, highest: f64) -> Self {
        Self { lowest, highest }
    }

    /// Position along the track, from 0 at the cold end to 1 at the warm end.
    pub(super) fn fraction_at(&self, celsius: f64) -> f32 {
        let span = self.highest - self.lowest;
        if span > f64::EPSILON {
            ((celsius - self.lowest) / span).clamp(0.0, 1.0) as f32
        } else {
            0.5
        }
    }

    /// Stretch the same palette to the actual baseline band and archive extremes.
    fn gradient_stops(&self, baseline: Option<TemperatureBaseline>) -> Vec<(f32, Color32)> {
        let Some(baseline) = baseline.filter(|stats| {
            stats.std_dev_c > f64::EPSILON && self.highest - self.lowest > f64::EPSILON
        }) else {
            // Without a meaningful spread, there is no band to color green.
            return vec![(0.0, ICY_BLUE), (1.0, BLOOD_RED)];
        };
        let cold_edge = self.fraction_at(baseline.average_c - baseline.std_dev_c);
        let warm_edge = self.fraction_at(baseline.average_c + baseline.std_dev_c);
        let mut stops = Vec::with_capacity(7);

        // The intermediate colors occupy fractions of each tail, not of the whole track.
        // If a deviation boundary meets or exceeds a record, there is no tail on that side.
        if cold_edge > 0.0 {
            stops.extend([(0.0, ICY_BLUE), (0.8 * cold_edge, TURQUOISE)]);
        }
        stops.extend([(cold_edge, GREEN), (warm_edge, GREEN)]);
        if warm_edge < 1.0 {
            stops.extend([
                (lerp(warm_edge..=1.0, 0.2), YELLOW),
                (lerp(warm_edge..=1.0, 0.6), ORANGE),
                (1.0, BLOOD_RED),
            ]);
        }
        stops
    }

    /// One mesh with a pair of vertices for each color stop, interpolating between stops.
    pub(super) fn paint_track(
        &self,
        painter: &Painter,
        rect: Rect,
        baseline: Option<TemperatureBaseline>,
    ) {
        let mut mesh = Mesh::default();
        for (fraction, color) in self.gradient_stops(baseline) {
            let x = lerp(rect.left()..=rect.right(), fraction);
            let index = mesh.vertices.len() as u32;
            mesh.colored_vertex(pos2(x, rect.top()), color);
            mesh.colored_vertex(pos2(x, rect.bottom()), color);
            if index >= 2 {
                mesh.add_triangle(index - 2, index, index + 1);
                mesh.add_triangle(index - 2, index + 1, index - 1);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
}
