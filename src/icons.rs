//! Small line icons and the brand mark, drawn with egui's painter so no image files are needed.

use crate::theme::{FOREST, ON_FOREST, ON_FOREST_MUTED};
use eframe::egui::{self, vec2, Color32, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// The line icons used by the app's controls and panels.
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Search,
    Pin,
    Calendar,
    Up,
    Down,
    Drop,
    Clock,
    Plus,
    Minus,
    Fit,
    Close,
    Sun,
    Moon,
}

impl Icon {
    /// Reserves space for a decorative icon and paints it in the center.
    pub(crate) fn show(self, ui: &mut Ui, space: Vec2, size: f32, color: Color32) {
        let (rect, _) = ui.allocate_exact_size(space, Sense::hover());
        self.paint(ui.painter(), rect.center(), size, color);
    }

    /// Paints the icon on a square of side `size`, centered at `center`.
    pub(crate) fn paint(self, painter: &Painter, center: Pos2, size: f32, color: Color32) {
        let scale = size / 20.0;
        let p = |x, y| center + vec2(x, y) * scale;
        let stroke = Stroke::new((1.6 * scale).max(1.0), color);
        let line = |x, y, u, v| painter.line_segment([p(x, y), p(u, v)], stroke);
        let path = |points: &[(f32, f32)]| {
            painter.add(egui::Shape::line(
                points.iter().map(|&(x, y)| p(x, y)).collect(),
                stroke,
            ));
        };
        match self {
            Self::Search => {
                painter.circle_stroke(p(-1.8, -1.8), 4.6 * scale, stroke);
                line(1.5, 1.5, 6.3, 6.3);
            }
            Self::Pin => {
                path(&[
                    (0.0, 7.5),
                    (-4.6, 1.1),
                    (-5.1, -2.6),
                    (-3.4, -5.5),
                    (0.0, -7.0),
                    (3.4, -5.5),
                    (5.1, -2.6),
                    (4.6, 1.1),
                    (0.0, 7.5),
                ]);
                painter.circle_stroke(p(0.0, -2.4), 1.55 * scale, stroke);
            }
            Self::Calendar => {
                painter.rect_stroke(
                    Rect::from_min_max(p(-7.0, -5.9), p(7.0, 7.0)),
                    2.0 * scale,
                    stroke,
                    egui::StrokeKind::Inside,
                );
                line(-6.5, -1.3, 6.5, -1.3);
                line(-3.5, -7.7, -3.5, -4.6);
                line(3.5, -7.7, 3.5, -4.6);
            }
            Self::Up => {
                line(0.0, 6.0, 0.0, -6.0);
                path(&[(-4.4, -1.5), (0.0, -6.0), (4.4, -1.5)]);
            }
            Self::Down => {
                line(0.0, -6.0, 0.0, 6.0);
                path(&[(-4.4, 1.5), (0.0, 6.0), (4.4, 1.5)]);
            }
            Self::Drop => {
                path(&[
                    (0.0, -7.1),
                    (4.5, -1.0),
                    (5.2, 2.0),
                    (3.8, 5.0),
                    (1.6, 6.5),
                    (-1.6, 6.5),
                    (-3.8, 5.0),
                    (-5.2, 2.0),
                    (-4.5, -1.0),
                    (0.0, -7.1),
                ]);
            }
            Self::Clock => {
                painter.circle_stroke(center, 6.7 * scale, stroke);
                path(&[(0.0, -4.2), (0.0, 0.0), (3.3, 1.6)]);
            }
            Self::Plus | Self::Minus => {
                line(-5.0, 0.0, 5.0, 0.0);
                if matches!(self, Self::Plus) {
                    line(0.0, -5.0, 0.0, 5.0);
                }
            }
            Self::Fit => {
                for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    path(&[(x * 2.0, y * 6.0), (x * 6.0, y * 6.0), (x * 6.0, y * 2.0)]);
                }
                painter.circle_filled(center, 1.2 * scale, color);
            }
            Self::Close => {
                line(-4.0, -4.0, 4.0, 4.0);
                line(4.0, -4.0, -4.0, 4.0);
            }
            Self::Sun => {
                painter.circle_stroke(center, 3.6 * scale, stroke);
                for ray in 0..8 {
                    let angle = ray as f32 * std::f32::consts::FRAC_PI_4;
                    let (sin, cos) = angle.sin_cos();
                    line(5.9 * cos, 5.9 * sin, 8.1 * cos, 8.1 * sin);
                }
            }
            Self::Moon => {
                // A crescent: the far side of a circle, closed by the bite another circle takes
                // out of it. The angles (in degrees, y pointing down) are where the circles meet.
                let arc =
                    |(x, y): (f32, f32), radius: f32, from: f32, to: f32| -> Vec<(f32, f32)> {
                        (0..=16)
                            .map(|step| {
                                let angle = (from + (to - from) * step as f32 / 16.0).to_radians();
                                (x + radius * angle.cos(), y + radius * angle.sin())
                            })
                            .collect()
                    };
                let mut outline = arc((0.0, 0.0), 7.0, 12.2, 257.8);
                outline.extend(arc((2.4, -2.4), 5.9, 228.8, 41.2));
                path(&outline);
            }
        }
    }
}

/// The app's logo: a compass star on a dark tile.
pub(crate) fn brand_mark(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 9, FOREST);
    let center = rect.center();
    let r = rect.width() * 0.29;
    let p = |x: f32, y: f32| center + vec2(x, y) * r;
    painter.circle_stroke(center, r, Stroke::new(0.8, ON_FOREST_MUTED));
    painter.add(egui::Shape::convex_polygon(
        vec![
            p(0.0, -0.93),
            p(0.25, -0.17),
            p(0.9, 0.0),
            p(0.25, 0.17),
            p(0.0, 0.93),
            p(-0.25, 0.17),
            p(-0.9, 0.0),
            p(-0.25, -0.17),
        ],
        ON_FOREST,
        Stroke::NONE,
    ));
    painter.circle_filled(center, 1.6, FOREST);
}
