use crate::{
    catalog::{Place, PLACES},
    theme::{self, Icon, CARD, GREEN, INK, LINE, MUTED},
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, Id, Painter, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui, WidgetInfo, WidgetType,
};

const WATER: Color32 = Color32::from_rgb(229, 239, 235);
const LAND: Color32 = Color32::from_rgb(205, 222, 201);
const COAST: Color32 = Color32::from_rgb(163, 188, 166);
const BORDERS: Color32 = Color32::from_rgb(171, 193, 172);
const GRID: Color32 = Color32::from_rgba_premultiplied(43, 65, 49, 75);
const MAP_LABEL: Color32 = Color32::from_rgb(94, 120, 106);

struct Polygon {
    points: Vec<Pos2>,
    triangles: Vec<usize>,
    rings: Vec<std::ops::Range<usize>>,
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

pub struct WorldMap {
    land: Vec<Polygon>,
    water: Vec<Polygon>,
    borders: Vec<Vec<Pos2>>,
}

impl WorldMap {
    pub fn load() -> Self {
        let mut map = Self {
            land: Vec::new(),
            water: Vec::new(),
            borders: Vec::new(),
        };
        for line in include_str!("../assets/world.txt").lines() {
            let Some((kind, shape)) = line.split_once(' ') else {
                continue;
            };
            let parse_points = |ring: &str| -> Vec<Pos2> {
                ring.split_whitespace()
                    .filter_map(|point| {
                        let (lon, lat) = point.split_once(',')?;
                        Some(project(lon.parse().ok()?, lat.parse().ok()?))
                    })
                    .collect()
            };
            match kind {
                "B" => map.borders.push(parse_points(shape)),
                "L" | "W" => {
                    if let Some(polygon) = Polygon::new(shape.split('|').map(parse_points)) {
                        if kind == "L" {
                            map.land.push(polygon);
                        } else {
                            map.water.push(polygon);
                        }
                    }
                }
                _ => {}
            }
        }
        map
    }

    fn draw(&self, painter: &Painter, t: Transform) {
        painter.rect_filled(t.rect, 0, WATER);
        for (layer, color) in [(&self.land, LAND), (&self.water, WATER)] {
            let mut mesh = egui::Mesh::default();
            for polygon in layer {
                if !t.rect.intersects(t.map_rect(polygon.bounds)) {
                    continue;
                }
                let offset = mesh.vertices.len() as u32;
                for point in &polygon.points {
                    mesh.colored_vertex(t.screen(*point), color);
                }
                mesh.indices
                    .extend(polygon.triangles.iter().map(|&i| offset + i as u32));
            }
            painter.add(egui::Shape::mesh(mesh));
            for polygon in layer {
                if !t.rect.intersects(t.map_rect(polygon.bounds)) {
                    continue;
                }
                for ring in &polygon.rings {
                    let positions = polygon.points[ring.clone()]
                        .iter()
                        .map(|p| t.screen(*p))
                        .collect();
                    painter.add(egui::Shape::closed_line(positions, Stroke::new(0.8, COAST)));
                }
            }
        }
        for points in &self.borders {
            if points.len() > 1 {
                painter.add(egui::Shape::line(
                    points.iter().map(|p| t.screen(*p)).collect(),
                    Stroke::new(0.6, BORDERS),
                ));
            }
        }
        for lon in (-180..=180).step_by(30) {
            painter.line_segment(
                [
                    t.screen(project(lon as f32, 90.0)),
                    t.screen(project(lon as f32, -90.0)),
                ],
                Stroke::new(0.45, GRID),
            );
        }
        for lat in (-90..=90).step_by(30) {
            painter.line_segment(
                [
                    t.screen(project(-180.0, lat as f32)),
                    t.screen(project(180.0, lat as f32)),
                ],
                Stroke::new(0.45, GRID),
            );
        }
    }
}

// Equirectangular coordinates, with a small horizontal stretch to suit a
// wide almanac view. Pins and Natural Earth geometry use the same projection.
fn project(lon: f32, lat: f32) -> Pos2 {
    pos2(lon, -lat * 0.95)
}

#[derive(Clone, Copy)]
struct Transform {
    rect: Rect,
    center: Pos2,
    scale: f32,
}

impl Transform {
    fn screen(self, world: Pos2) -> Pos2 {
        self.rect.center() + (world - self.center) * self.scale
    }

    fn world(self, screen: Pos2) -> Pos2 {
        self.center + (screen - self.rect.center()) / self.scale
    }

    fn map_rect(self, world: Rect) -> Rect {
        Rect::from_min_max(self.screen(world.min), self.screen(world.max))
    }
}

pub struct MapView {
    center: Pos2,
    zoom: f32,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            center: project(0.0, 12.0),
            zoom: 1.0,
        }
    }
}

impl MapView {
    pub fn focus(&mut self, place: &Place) {
        self.center = project(place.lon, place.lat);
        self.zoom = 3.55;
    }

    fn transform(&self, rect: Rect) -> Transform {
        let base = (rect.width() / 370.0).min(rect.height() / 150.0).max(0.1);
        Transform {
            rect,
            center: self.center,
            scale: base * self.zoom,
        }
    }

    fn zoom_at(&mut self, rect: Rect, at: Pos2, factor: f32) {
        let fixed = self.transform(rect).world(at);
        self.zoom = (self.zoom * factor).clamp(1.0, 16.0);
        self.center += fixed - self.transform(rect).world(at);
        self.clamp_center();
    }

    fn clamp_center(&mut self) {
        self.center.x = self.center.x.clamp(-180.0, 180.0);
        self.center.y = self.center.y.clamp(-82.0, 82.0);
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        map: &WorldMap,
        height: f32,
        selected: Option<&Place>,
    ) -> Option<&'static Place> {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        if !ui.is_rect_visible(rect) {
            return None;
        }
        let painter = ui.painter().with_clip_rect(rect);
        let pointer_pos = ui.input(|input| input.pointer.hover_pos());
        if response.dragged() {
            self.center -= response.drag_delta() / self.transform(rect).scale;
            self.clamp_center();
        } else if let Some(pointer) = pointer_pos.filter(|_| response.hovered()) {
            let zoom = ui.input(|input| input.zoom_delta());
            if (zoom - 1.0).abs() > 0.001 {
                self.zoom_at(rect, pointer, zoom);
            }
        }

        let t = self.transform(rect);
        map.draw(&painter, t);
        if self.zoom < 2.0 && rect.width() > 456.0 {
            for (label, lon, lat) in [
                ("P A C I F I C", -143.0, 7.0),
                ("A T L A N T I C", -40.0, 22.0),
                ("I N D I A N", 77.0, -27.0),
            ] {
                painter.text(
                    t.screen(project(lon, lat)),
                    Align2::CENTER_CENTER,
                    label,
                    theme::strong(8.5),
                    MAP_LABEL,
                );
            }
        }

        let point = |place: &Place| t.screen(project(place.lon, place.lat));
        let hit = response.interact_pointer_pos().or(pointer_pos);
        let hovered = hit
            .filter(|_| (response.hovered() || response.clicked()) && !response.dragged())
            .and_then(|hit| {
                PLACES
                    .iter()
                    .filter_map(|place| {
                        let at = point(place);
                        let d = at.distance(hit);
                        (rect.contains(at) && d <= 12.0).then_some((d, place))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, place)| place)
            });

        for place in PLACES {
            let at = point(place);
            if rect.contains(at) {
                painter.circle(at, 3.1, GREEN, Stroke::new(0.9, CARD));
            }
        }
        for (place, active) in [(selected, true), (hovered, false)] {
            if let Some(place) = place {
                if !active && selected.is_some_and(|selection| selection.id == place.id) {
                    continue;
                }
                let at = point(place);
                if rect.shrink(1.0).contains(at) {
                    painter.circle(at, 8.6, CARD, Stroke::new(1.0, GREEN));
                    painter.circle_filled(at, 5.5, GREEN);
                    if active && hovered.is_some_and(|hover| hover.id != place.id) {
                        continue;
                    }
                    paint_label(&painter, rect, at, place);
                }
            }
        }

        let north = rect.left_bottom() + vec2(21.0, -21.0);
        painter.circle(north, 12.0, CARD, Stroke::new(0.8, COAST));
        painter.text(north, Align2::CENTER_CENTER, "N", theme::strong(9.5), MUTED);
        painter.add(egui::Shape::convex_polygon(
            vec![
                north + vec2(-3.0, -10.0),
                north + vec2(3.0, -10.0),
                north + vec2(0.0, -15.0),
            ],
            GREEN,
            Stroke::NONE,
        ));

        if response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if response.hovered() {
            ui.ctx().set_cursor_icon(if hovered.is_some() {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Grab
            });
        }

        let button_at = rect.right_top() + vec2(-40.0, 10.0);
        for (i, icon, label) in [
            (0, Icon::Plus, "Zoom in"),
            (1, Icon::Minus, "Zoom out"),
            (2, Icon::Fit, "World view"),
        ] {
            let button =
                Rect::from_min_size(button_at + vec2(0.0, i as f32 * 34.0), vec2(30.0, 30.0));
            let hit = ui.interact(button, Id::new((response.id, i)), Sense::click());
            hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
            let active = hit.hovered() || hit.has_focus();
            painter.rect(
                button,
                6,
                if active { theme::MINT } else { CARD },
                Stroke::new(1.0, if active { GREEN } else { LINE }),
                StrokeKind::Inside,
            );
            icon.paint(&painter, button.center(), 17.0, INK);
            if hit
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(label)
                .clicked()
            {
                match icon {
                    Icon::Plus => self.zoom_at(rect, rect.center(), 1.55),
                    Icon::Minus => self.zoom_at(rect, rect.center(), 1.0 / 1.55),
                    Icon::Fit => *self = Self::default(),
                    _ => unreachable!(),
                }
                ui.ctx().request_repaint();
            }
        }

        if response.clicked() {
            hovered
        } else {
            None
        }
    }
}

fn paint_label(painter: &Painter, map_rect: Rect, point: Pos2, place: &Place) {
    let galley = painter.layout_no_wrap(place.city.to_owned(), theme::strong(11.0), CARD);
    let size = galley.size() + vec2(16.0, 8.0);
    let x = if point.x + 12.0 + size.x < map_rect.right() - 5.0 {
        point.x + 12.0
    } else {
        point.x - size.x - 12.0
    }
    .max(map_rect.left() + 4.0);
    let y = (point.y - size.y * 0.5).clamp(map_rect.top() + 4.0, map_rect.bottom() - size.y - 4.0);
    let rect = Rect::from_min_size(pos2(x, y), size);
    painter.rect_filled(rect, 5, theme::DARK);
    painter.galley(rect.min + vec2(8.0, 4.0), galley, CARD);
}

pub fn coordinates(place: &Place) -> String {
    format!(
        "{:.2}° {}  ·  {:.2}° {}",
        place.lat.abs(),
        if place.lat < 0.0 { "S" } else { "N" },
        place.lon.abs(),
        if place.lon < 0.0 { "W" } else { "E" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_map_contains_all_layers() {
        let map = WorldMap::load();
        assert!(map.land.len() > 100);
        assert!(map.water.len() > 10);
        assert!(map.borders.len() > 100);
        assert!(map.land.iter().all(|poly| !poly.triangles.is_empty()));
    }

    #[test]
    fn zoom_retains_the_point_under_the_pointer() {
        let mut view = MapView::default();
        let rect = Rect::from_min_size(pos2(70.0, 5.0), vec2(620.0, 300.0));
        let at = rect.center() + vec2(50.0, 17.0);
        let before = view.transform(rect).world(at);
        view.zoom_at(rect, at, 2.0);
        assert!(view.transform(rect).world(at).distance(before) < 0.001);
    }
}
