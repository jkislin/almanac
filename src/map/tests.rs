use super::{projection::Transform, view::MapView, world::WorldMap};
use eframe::egui::{Rect, pos2, vec2};

#[test]
fn bundled_map_contains_all_layers() {
    let map = WorldMap::load();
    assert!(map.land.len() > 100);
    assert!(map.lakes.len() > 10);
    assert!(map.borders.len() > 100);
    assert!(map.land.iter().all(|polygon| !polygon.triangles.is_empty()));
}

#[test]
fn zoom_retains_the_point_under_the_pointer() {
    let mut view = MapView::default();
    let rect = Rect::from_min_size(pos2(70.0, 5.0), vec2(620.0, 300.0));
    let at = rect.center() + vec2(50.0, 17.0);
    let before = view.transform(rect).to_world(at);
    view.zoom_at(rect, at, 2.0);
    assert!(view.transform(rect).to_world(at).distance(before) < 0.001);
}

#[test]
fn screen_and_world_coordinates_round_trip() {
    let transform = Transform {
        rect: Rect::from_min_size(pos2(10.0, 20.0), vec2(400.0, 200.0)),
        center: pos2(-74.0, -40.0),
        scale: 3.0,
    };
    let world_point = pos2(-70.0, -38.0);
    let back = transform.to_world(transform.to_screen(world_point));
    assert!(back.distance(world_point) < 0.001);
}
