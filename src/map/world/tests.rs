use super::*;
use crate::theme::Palette;
use eframe::egui::{CentralPanel, Context, Shape, pos2};

#[test]
fn the_map_draws_borders_crossing_the_clip_without_submitting_offscreen_paths() {
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 200.0));
    let transform = Transform {
        rect,
        center: pos2(0.0, 0.0),
        scale: 1.0,
    };
    // Only the middle of the map is visible. The first path crosses it, even though
    // neither endpoint is visible; the second path is behind the scroll area's clip.
    let clip = rect.shrink(60.0);
    let crossing = vec![pos2(-90.0, 0.0), pos2(90.0, 0.0)];
    let hidden = vec![pos2(-90.0, 70.0), pos2(90.0, 70.0)];
    let map = WorldMap {
        land: Vec::new(),
        lakes: Vec::new(),
        borders: [crossing.clone(), hidden]
            .into_iter()
            .filter_map(Border::new)
            .collect(),
    };
    let colors = &Palette::LIGHT.map;
    let output = Context::default().run(Default::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            map.draw(&ui.painter().with_clip_rect(clip), transform, colors);
        });
    });
    let paths: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Path(path)
                if path.stroke.color == egui::epaint::ColorMode::Solid(colors.borders) =>
            {
                Some(path.points.as_slice())
            }
            _ => None,
        })
        .collect();
    let expected: Vec<_> = crossing
        .into_iter()
        .map(|point| transform.to_screen(point))
        .collect();
    assert_eq!(paths, [expected.as_slice()]);
}
