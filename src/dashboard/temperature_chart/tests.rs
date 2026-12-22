use super::Axes;
use eframe::egui::{pos2, Rect};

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
