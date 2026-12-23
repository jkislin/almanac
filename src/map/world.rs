//! The bundled world map: land, lakes and country borders from Natural Earth.

use super::projection::{project, Transform};
use crate::theme::MapColors;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke};
use std::ops::Range;

#[cfg(test)]
mod tests;

/// `scripts/make_map.py` regenerates this file.
const MAP_DATA: &str = include_str!("../../assets/world.txt");

/// A landmass or lake: an outer ring plus any holes, triangulated once so it can be filled quickly.
pub(super) struct Polygon {
    points: Vec<Pos2>,
    pub(super) triangles: Vec<usize>,
    /// Where each ring (the outer boundary first, then the holes) sits in `points`.
    rings: Vec<Range<usize>>,
    bounds: Rect,
}

impl Polygon {
    fn from_rings(rings: impl Iterator<Item = Vec<Pos2>>) -> Option<Self> {
        let mut points = Vec::new();
        let mut boundaries = Vec::new();
        let mut bounds = Rect::NOTHING;
        for mut ring in rings {
            // The input can repeat the first point to close the ring; earcut closes it itself.
            if ring.first() == ring.last() {
                ring.pop();
            }
            if ring.len() < 3 {
                if boundaries.is_empty() {
                    return None;
                }
                continue;
            }
            boundaries.push(points.len()..points.len() + ring.len());
            for &point in &ring {
                bounds.extend_with(point);
            }
            points.extend(ring);
        }
        if points.is_empty() {
            return None;
        }
        // Earcut takes a flat x/y array and the starting point index for each hole.
        let xy: Vec<_> = points
            .iter()
            .flat_map(|p| [f64::from(p.x), f64::from(p.y)])
            .collect();
        let holes: Vec<_> = boundaries.iter().skip(1).map(|ring| ring.start).collect();
        let triangles = earcutr::earcut(&xy, &holes, 2).ok()?;
        Some(Self {
            points,
            triangles,
            rings: boundaries,
            bounds,
        })
    }
}

pub(super) struct Border {
    points: Vec<Pos2>,
    bounds: Rect,
}

impl Border {
    fn new(points: Vec<Pos2>) -> Option<Self> {
        (points.len() > 1).then(|| Self {
            bounds: Rect::from_points(&points),
            points,
        })
    }
}

/// Projected basemap layers, loaded once and reused as the user pans or zooms.
pub(super) struct WorldMap {
    pub(super) land: Vec<Polygon>,
    pub(super) lakes: Vec<Polygon>,
    pub(super) borders: Vec<Border>,
}

impl WorldMap {
    /// Parses the bundled data. Each line is a layer code (`L` land, `W` lake, `B` border) and then
    /// rings of `lon,lat` points. A polygon's rings are separated by `|`, outer ring first.
    pub(super) fn load() -> Self {
        let mut map = Self {
            land: Vec::new(),
            lakes: Vec::new(),
            borders: Vec::new(),
        };
        for line in MAP_DATA.lines() {
            let Some((layer, coordinates)) = line.split_once(' ') else {
                continue;
            };
            let polygon = || Polygon::from_rings(coordinates.split('|').map(parse_points));
            match layer {
                "B" => map.borders.extend(Border::new(parse_points(coordinates))),
                "L" => map.land.extend(polygon()),
                "W" => map.lakes.extend(polygon()),
                _ => {}
            }
        }
        map
    }

    pub(super) fn draw(&self, painter: &Painter, transform: Transform, colors: &MapColors) {
        // Include enough room for the strokes and antialiasing at the clip edge.
        let visible = transform.rect_to_world(painter.clip_rect().expand(2.0));
        painter.rect_filled(transform.rect, 0, colors.water);
        draw_polygons(
            painter,
            transform,
            visible,
            &self.land,
            colors.land,
            colors.coast,
        );
        draw_polygons(
            painter,
            transform,
            visible,
            &self.lakes,
            colors.water,
            colors.coast,
        );
        let stroke = Stroke::new(0.6_f32, colors.borders);
        painter.extend(
            self.borders
                .iter()
                .filter(|border| visible.intersects(border.bounds))
                .map(|border| {
                    let points = border
                        .points
                        .iter()
                        .map(|&point| transform.to_screen(point))
                        .collect();
                    egui::Shape::line(points, stroke)
                }),
        );
        draw_graticule(painter, transform, colors.grid);
    }
}

/// Space-separated `lon,lat` pairs; malformed pairs are skipped.
fn parse_points(ring: &str) -> Vec<Pos2> {
    ring.split_whitespace()
        .filter_map(|point| {
            let (longitude, latitude) = point.split_once(',')?;
            Some(project(longitude.parse().ok()?, latitude.parse().ok()?))
        })
        .collect()
}

/// Batches the visible polygon fills in one mesh, then draws the ring outlines.
fn draw_polygons(
    painter: &Painter,
    transform: Transform,
    visible: Rect,
    polygons: &[Polygon],
    fill: Color32,
    outline: Color32,
) {
    let mut mesh = egui::Mesh::default();
    let mut outlines = Vec::new();
    let stroke = Stroke::new(0.8_f32, outline);
    for polygon in polygons
        .iter()
        .filter(|polygon| visible.intersects(polygon.bounds))
    {
        let offset = mesh.vertices.len();
        for &point in &polygon.points {
            mesh.colored_vertex(transform.to_screen(point), fill);
        }
        mesh.indices
            .extend(polygon.triangles.iter().map(|&i| (offset + i) as u32));
        for ring in &polygon.rings {
            let vertices = &mesh.vertices[offset + ring.start..offset + ring.end];
            let points = vertices.iter().map(|vertex| vertex.pos).collect();
            outlines.push(egui::Shape::closed_line(points, stroke));
        }
    }
    if !mesh.is_empty() {
        painter.add(egui::Shape::mesh(mesh));
    }
    painter.extend(outlines);
}

/// Faint meridians and parallels every 30 degrees.
fn draw_graticule(painter: &Painter, t: Transform, color: Color32) {
    let stroke = Stroke::new(0.45_f32, color);
    for lon in (-180..=180).step_by(30) {
        painter.line_segment(
            [
                t.to_screen(project(lon as f32, 90.0)),
                t.to_screen(project(lon as f32, -90.0)),
            ],
            stroke,
        );
    }
    for lat in (-90..=90).step_by(30) {
        painter.line_segment(
            [
                t.to_screen(project(-180.0, lat as f32)),
                t.to_screen(project(180.0, lat as f32)),
            ],
            stroke,
        );
    }
}
