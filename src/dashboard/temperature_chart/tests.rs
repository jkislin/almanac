use super::{forecast_legend, Axes, FORECAST_DIAMOND_RADIUS};
use crate::theme::{self, Palette};
use eframe::egui::{pos2, vec2, CentralPanel, Context, Rect, Shape};

#[test]
fn picking_a_year_inverts_the_horizontal_scale() {
    let area = Rect::from_min_max(pos2(40.0, 20.0), pos2(640.0, 220.0));
    let axes = Axes::new(area, 1980..=2026, -20.0..=35.0);
    for year in 1980..=2026 {
        assert_eq!(axes.year_at(axes.year_x(year)), year);
    }
    assert!(axes.temperature_y(-20.0) > axes.temperature_y(35.0));
}

#[test]
fn a_single_instance_is_centered() {
    let area = Rect::from_min_max(pos2(40.0, 20.0), pos2(640.0, 220.0));
    let axes = Axes::new(area, 1980..=1980, 0.0..=20.0);
    assert_eq!(axes.year_x(1980), area.center().x);
    assert_eq!(axes.year_at(area.left()), 1980);
    assert_eq!(axes.year_at(area.right()), 1980);
}

#[test]
fn the_forecast_legend_draws_a_diamond_with_room_for_its_outline() {
    let ctx = Context::default();
    theme::install(&ctx);
    let output = ctx.run(Default::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| forecast_legend(ui, theme::colors(ui)));
    });
    let marker = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Path(path) if path.closed && path.points.len() == 4 => Some(path),
            _ => None,
        })
        .unwrap();
    let center = marker.visual_bounding_rect().center();
    let radius = FORECAST_DIAMOND_RADIUS;
    for offset in [
        vec2(-radius, 0.0),
        vec2(0.0, -radius),
        vec2(radius, 0.0),
        vec2(0.0, radius),
    ] {
        assert!(marker
            .points
            .iter()
            .any(|point| point.distance(center + offset) < 0.01));
    }
    assert_eq!(marker.fill, Palette::LIGHT.card);
}
