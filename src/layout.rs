//! Layout helpers shared by every screen.

use eframe::egui::{pos2, Align, Layout, Rect, Ui, UiBuilder};

/// Content never gets wider than this, however large the window.
pub const MAX_CONTENT_WIDTH: f32 = 1216.0;

/// Like egui's equal-width columns, but the caller chooses each column's share of the width.
pub fn columns<R>(ui: &mut Ui, fractions: &[f32], gap: f32, add: impl FnOnce(&mut [Ui]) -> R) -> R {
    let outer = ui.available_rect_before_wrap();
    let available = (outer.width() - gap * (fractions.len() - 1) as f32).max(0.0);
    let row_id = ui.next_auto_id();
    let mut x = outer.left();
    let mut children: Vec<_> = fractions
        .iter()
        .enumerate()
        .map(|(index, fraction)| {
            let width = available * fraction;
            let rect = Rect::from_x_y_ranges(x..=(x + width), outer.y_range());
            x += width + gap;
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(row_id.with(index))
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            child.set_width(width);
            child
        })
        .collect();
    let result = add(&mut children);
    let bottom = children
        .iter()
        .map(|child| child.min_rect().bottom())
        .fold(outer.top(), f32::max);
    ui.advance_cursor_after_rect(Rect::from_min_max(outer.min, pos2(outer.right(), bottom)));
    result
}

/// Centers `add`'s content in a column no wider than `max_width`.
pub fn centered<R>(ui: &mut Ui, max_width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width().min(max_width);
    let gap = (ui.available_width() - width) * 0.5;
    let outer = ui.available_rect_before_wrap();
    let rect = Rect::from_x_y_ranges(
        (outer.left() + gap)..=(outer.right() - gap),
        outer.y_range(),
    );
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.set_width(width);
        add(ui)
    })
    .inner
}
