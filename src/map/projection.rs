//! Converting between longitude/latitude, flat "world" coordinates and points on screen.

use eframe::egui::{pos2, Pos2, Rect};

/// Longitude and latitude to flat world coordinates: equirectangular, with latitude scaled a
/// little to suit a wide almanac view. Pins and the Natural Earth geometry share this projection.
pub(super) fn project(lon: f32, lat: f32) -> Pos2 {
    pos2(lon, -lat * 0.95)
}

/// Maps world coordinates onto a map's screen rectangle for the current center and scale.
#[derive(Clone, Copy)]
pub(super) struct Transform {
    pub(super) rect: Rect,
    pub(super) center: Pos2,
    pub(super) scale: f32,
}

impl Transform {
    pub(super) fn to_screen(self, world: Pos2) -> Pos2 {
        self.rect.center() + (world - self.center) * self.scale
    }

    pub(super) fn to_world(self, screen: Pos2) -> Pos2 {
        self.center + (screen - self.rect.center()) / self.scale
    }

    pub(super) fn rect_to_screen(self, world: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(world.min), self.to_screen(world.max))
    }
}
