//! The bundled world map: land, lakes and country borders from Natural Earth.

use super::projection::{project, Transform};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke};
use std::ops::Range;

const WATER: Color32 = Color32::from_rgb(229, 239, 235);
const LAND: Color32 = Color32::from_rgb(205, 222, 201);
pub(super) const COAST: Color32 = Color32::from_rgb(163, 188, 166);
const BORDERS: Color32 = Color32::from_rgb(171, 193, 172);
const GRID: Color32 = Color32::from_rgba_premultiplied(43, 65, 49, 75);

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
    fn new(rings: impl Iterator<Item = Vec<Pos2>>) -> Option<Self> {
        let mut points = Vec::new();
        let mut boundaries = Vec::new();
        let mut bounds = Rect::NOTHING;
        for mut ring in rings {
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

pub(super) struct WorldMap {
    pub(super) land: Vec<Polygon>,
    pub(super) lakes: Vec<Polygon>,
    pub(super) borders: Vec<Vec<Pos2>>,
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
            let Some((layer, shape)) = line.split_once(' ') else {
                continue;
            };
            let polygon = || Polygon::new(shape.split('|').map(parse_points));
            match layer {
                "B" => map.borders.push(parse_points(shape)),
                "L" => map.land.extend(polygon()),
                "W" => map.lakes.extend(polygon()),
                _ => {}
            }
        }
        map
    }

    pub(super) fn draw(&self, painter: &Painter, t: Transform) {
        painter.rect_filled(t.rect, 0, WATER);
        draw_polygons(painter, t, &self.land, LAND);
        draw_polygons(painter, t, &self.lakes, WATER);
        for border in self.borders.iter().filter(|border| border.len() > 1) {
            painter.add(egui::Shape::line(
                border.iter().map(|&point| t.to_screen(point)).collect(),
                Stroke::new(0.6, BORDERS),
            ));
        }
        draw_graticule(painter, t);
    }
}

/// Space-separated `lon,lat` pairs; malformed pairs are skipped.
fn parse_points(ring: &str) -> Vec<Pos2> {
    ring.split_whitespace()
        .filter_map(|point| {
            let (lon, lat) = point.split_once(',')?;
            Some(project(lon.parse().ok()?, lat.parse().ok()?))
        })
        .collect()
}

/// Fills the polygons on screen with one mesh, then outlines each of their rings.
fn draw_polygons(painter: &Painter, t: Transform, polygons: &[Polygon], fill: Color32) {
    let on_screen: Vec<&Polygon> = polygons
        .iter()
        .filter(|polygon| t.rect.intersects(t.rect_to_screen(polygon.bounds)))
        .collect();

    let mut mesh = egui::Mesh::default();
    for polygon in &on_screen {
        let offset = mesh.vertices.len() as u32;
        for &point in &polygon.points {
            mesh.colored_vertex(t.to_screen(point), fill);
        }
        mesh.indices
            .extend(polygon.triangles.iter().map(|&i| offset + i as u32));
    }
    painter.add(egui::Shape::mesh(mesh));

    for polygon in on_screen {
        for ring in &polygon.rings {
            let outline = polygon.points[ring.clone()]
                .iter()
                .map(|&point| t.to_screen(point))
                .collect();
            painter.add(egui::Shape::closed_line(outline, Stroke::new(0.8, COAST)));
        }
    }
}

/// Faint meridians and parallels every 30 degrees.
fn draw_graticule(painter: &Painter, t: Transform) {
    let stroke = Stroke::new(0.45, GRID);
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
