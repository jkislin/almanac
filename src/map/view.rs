//! The pan-and-zoom map widget: the world, city pins, a compass and zoom buttons.

use super::{
    projection::{project, Transform},
    world::WorldMap,
};
use crate::{
    catalog::{Place, PLACES},
    icons::Icon,
    theme::{self, Palette, FOREST, ON_FOREST},
};
use eframe::egui::{
    self, pos2, vec2, Align2, CursorIcon, Id, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, WidgetInfo, WidgetType,
};

/// How much of the world, in world units, fits the map at zoom 1.
const WORLD_WIDTH: f32 = 370.0;
const WORLD_HEIGHT: f32 = 150.0;
/// The zoom right after a city is opened, and the limits of zooming.
const CITY_ZOOM: f32 = 3.55;
const MIN_ZOOM: f32 = 1.0;
const MAX_ZOOM: f32 = 16.0;
/// What each press of a zoom button multiplies the zoom by.
const ZOOM_STEP: f32 = 1.55;
/// A pin counts as hovered when the pointer is this close to it.
const PIN_HIT_RADIUS: f32 = 12.0;

/// Ocean names appear only on a wide, zoomed-out map.
const OCEAN_NAMES_MAX_ZOOM: f32 = 2.0;
const OCEAN_NAMES_MIN_WIDTH: f32 = 456.0;
const OCEAN_NAMES: [(&str, f32, f32); 3] = [
    ("P A C I F I C", -143.0, 7.0),
    ("A T L A N T I C", -40.0, 22.0),
    ("I N D I A N", 77.0, -27.0),
];

/// The buttons stacked in the map's top-right corner.
#[derive(Clone, Copy)]
enum Control {
    ZoomIn,
    ZoomOut,
    WorldView,
}

impl Control {
    const ALL: [Self; 3] = [Self::ZoomIn, Self::ZoomOut, Self::WorldView];

    fn label(self) -> &'static str {
        match self {
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::WorldView => "World view",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::ZoomIn => Icon::Plus,
            Self::ZoomOut => Icon::Minus,
            Self::WorldView => Icon::Fit,
        }
    }
}

/// Where the map is centered (in world coordinates) and how far it is zoomed in.
pub(super) struct MapView {
    center: Pos2,
    zoom: f32,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            center: project(0.0, 12.0),
            zoom: MIN_ZOOM,
        }
    }
}

impl MapView {
    /// Centers and zooms in on `place`.
    pub(super) fn focus(&mut self, place: &Place) {
        self.center = project(place.lon, place.lat);
        self.zoom = CITY_ZOOM;
    }

    pub(super) fn transform(&self, rect: Rect) -> Transform {
        let base = (rect.width() / WORLD_WIDTH)
            .min(rect.height() / WORLD_HEIGHT)
            .max(0.1);
        Transform {
            rect,
            center: self.center,
            scale: base * self.zoom,
        }
    }

    /// Zooms by `factor`, keeping the world point under `at` where it is.
    pub(super) fn zoom_at(&mut self, rect: Rect, at: Pos2, factor: f32) {
        let fixed = self.transform(rect).to_world(at);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.center += fixed - self.transform(rect).to_world(at);
        self.clamp_center();
    }

    fn clamp_center(&mut self) {
        self.center.x = self.center.x.clamp(-180.0, 180.0);
        self.center.y = self.center.y.clamp(-82.0, 82.0);
    }

    /// Draws the map and handles panning, zooming and pin clicks. Returns the city whose pin was clicked.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        world: &WorldMap,
        height: f32,
        selected: Option<&Place>,
    ) -> Option<&'static Place> {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        if !ui.is_rect_visible(rect) {
            return None;
        }
        let painter = ui.painter().with_clip_rect(rect);
        let pointer = ui.input(|input| input.pointer.hover_pos());
        self.pan_and_zoom(ui, &response, pointer);

        let colors = theme::colors(ui);
        let t = self.transform(rect);
        world.draw(&painter, t, &colors.map);
        if self.zoom < OCEAN_NAMES_MAX_ZOOM && rect.width() > OCEAN_NAMES_MIN_WIDTH {
            paint_ocean_names(&painter, t, colors);
        }

        let hovered = hovered_place(&response, pointer, t);
        paint_pins(&painter, t, colors, selected, hovered);
        paint_compass(&painter, rect, colors);
        set_cursor(ui.ctx(), &response, hovered.is_some());
        self.zoom_buttons(ui, &painter, response.id, rect);

        hovered.filter(|_| response.clicked())
    }

    fn pan_and_zoom(&mut self, ui: &Ui, response: &Response, pointer: Option<Pos2>) {
        let rect = response.rect;
        if response.dragged() {
            self.center -= response.drag_delta() / self.transform(rect).scale;
            self.clamp_center();
        } else if let Some(pointer) = pointer.filter(|_| response.hovered()) {
            let zoom = ui.input(|input| input.zoom_delta());
            if (zoom - 1.0).abs() > 0.001 {
                self.zoom_at(rect, pointer, zoom);
            }
        }
    }

    fn zoom_buttons(&mut self, ui: &mut Ui, painter: &Painter, map_id: Id, rect: Rect) {
        let colors = theme::colors(ui);
        let first_button = rect.right_top() + vec2(-40.0, 10.0);
        for (index, control) in Control::ALL.into_iter().enumerate() {
            let button = Rect::from_min_size(
                first_button + vec2(0.0, index as f32 * 34.0),
                vec2(30.0, 30.0),
            );
            let response = ui.interact(button, Id::new((map_id, index)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, control.label()));
            let active = response.hovered() || response.has_focus();
            painter.rect(
                button,
                6,
                if active { colors.mint } else { colors.card },
                Stroke::new(1.0, if active { colors.green } else { colors.line }),
                StrokeKind::Inside,
            );
            control
                .icon()
                .paint(painter, button.center(), 17.0, colors.ink);
            let clicked = response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(control.label())
                .clicked();
            if clicked {
                match control {
                    Control::ZoomIn => self.zoom_at(rect, rect.center(), ZOOM_STEP),
                    Control::ZoomOut => self.zoom_at(rect, rect.center(), 1.0 / ZOOM_STEP),
                    Control::WorldView => *self = Self::default(),
                }
                ui.ctx().request_repaint();
            }
        }
    }
}

fn pin_position(t: Transform, place: &Place) -> Pos2 {
    t.to_screen(project(place.lon, place.lat))
}

/// The pin under the pointer, if any (not while dragging).
fn hovered_place(
    response: &Response,
    pointer: Option<Pos2>,
    t: Transform,
) -> Option<&'static Place> {
    let at = response.interact_pointer_pos().or(pointer)?;
    if !(response.hovered() || response.clicked()) || response.dragged() {
        return None;
    }
    PLACES
        .iter()
        .filter_map(|place| {
            let pin = pin_position(t, place);
            let distance = pin.distance(at);
            (t.rect.contains(pin) && distance <= PIN_HIT_RADIUS).then_some((distance, place))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, place)| place)
}

fn paint_pins(
    painter: &Painter,
    t: Transform,
    colors: &Palette,
    selected: Option<&Place>,
    hovered: Option<&Place>,
) {
    for place in PLACES {
        let at = pin_position(t, place);
        if t.rect.contains(at) {
            painter.circle(at, 3.1, colors.green, Stroke::new(0.9, colors.card));
        }
    }
    if let Some(place) = selected {
        // The selected city's name hides while another city is hovered.
        let name_hidden = hovered.is_some_and(|other| other.id != place.id);
        paint_highlight(painter, t, colors, place, !name_hidden);
    }
    let hovered_other =
        hovered.filter(|hover| !selected.is_some_and(|chosen| chosen.id == hover.id));
    if let Some(place) = hovered_other {
        paint_highlight(painter, t, colors, place, true);
    }
}

fn paint_highlight(
    painter: &Painter,
    t: Transform,
    colors: &Palette,
    place: &Place,
    with_name: bool,
) {
    let at = pin_position(t, place);
    if !t.rect.shrink(1.0).contains(at) {
        return;
    }
    painter.circle(at, 8.6, colors.card, Stroke::new(1.0, colors.green));
    painter.circle_filled(at, 5.5, colors.green);
    if with_name {
        paint_name(painter, t.rect, at, place);
    }
}

/// A dark tag with the city's name beside its pin, kept inside the map.
fn paint_name(painter: &Painter, map_rect: Rect, pin: Pos2, place: &Place) {
    let galley = painter.layout_no_wrap(place.city.to_owned(), theme::strong(11.0), ON_FOREST);
    let size = galley.size() + vec2(16.0, 8.0);
    let x = if pin.x + 12.0 + size.x < map_rect.right() - 5.0 {
        pin.x + 12.0
    } else {
        pin.x - size.x - 12.0
    }
    .max(map_rect.left() + 4.0);
    let y = (pin.y - size.y * 0.5).clamp(map_rect.top() + 4.0, map_rect.bottom() - size.y - 4.0);
    let rect = Rect::from_min_size(pos2(x, y), size);
    painter.rect_filled(rect, 5, FOREST);
    painter.galley(rect.min + vec2(8.0, 4.0), galley, ON_FOREST);
}

fn paint_ocean_names(painter: &Painter, t: Transform, colors: &Palette) {
    for (name, lon, lat) in OCEAN_NAMES {
        painter.text(
            t.to_screen(project(lon, lat)),
            Align2::CENTER_CENTER,
            name,
            theme::strong(8.5),
            colors.map.ocean_names,
        );
    }
}

fn paint_compass(painter: &Painter, rect: Rect, colors: &Palette) {
    let center = rect.left_bottom() + vec2(21.0, -21.0);
    painter.circle(
        center,
        12.0,
        colors.card,
        Stroke::new(0.8, colors.map.coast),
    );
    painter.text(
        center,
        Align2::CENTER_CENTER,
        "N",
        theme::strong(9.5),
        colors.muted,
    );
    painter.add(egui::Shape::convex_polygon(
        vec![
            center + vec2(-3.0, -10.0),
            center + vec2(3.0, -10.0),
            center + vec2(0.0, -15.0),
        ],
        colors.green,
        Stroke::NONE,
    ));
}

fn set_cursor(ctx: &egui::Context, response: &Response, over_pin: bool) {
    if response.dragged() {
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    } else if response.hovered() {
        ctx.set_cursor_icon(if over_pin {
            CursorIcon::PointingHand
        } else {
            CursorIcon::Grab
        });
    }
}
