//! Layout helpers shared by every screen.

use eframe::egui::{pos2, Align, Frame, InnerResponse, Layout, Rect, Ui, UiBuilder};

const MAX_CONTENT_WIDTH: f32 = 1216.0;

/// Keeps the masthead and page content aligned.
pub(crate) const PAGE_SIDE_MARGIN: i8 = 19;

/// A row of columns. `fractions` should add up to 1 and divide the width left after gaps.
pub(crate) fn columns<R>(
    ui: &mut Ui,
    fractions: &[f32],
    gap: f32,
    add: impl FnOnce(&mut [Ui]) -> R,
) -> R {
    let outer = ui.available_rect_before_wrap();
    let available = (outer.width() - gap * fractions.len().saturating_sub(1) as f32).max(0.0);
    let row_id = ui.next_auto_id();
    let mut left = outer.left();
    let mut children = Vec::with_capacity(fractions.len());
    for (index, fraction) in fractions.iter().enumerate() {
        let width = available * fraction;
        let rect = Rect::from_x_y_ranges(left..=(left + width), outer.y_range());
        let mut column = ui.new_child(
            UiBuilder::new()
                .id_salt(row_id.with(index))
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        );
        column.set_width(width);
        children.push(column);
        left += width + gap;
    }
    let result = add(&mut children);
    let bottom = children
        .iter()
        .map(|child| child.min_rect().bottom())
        .fold(outer.top(), f32::max);
    ui.advance_cursor_after_rect(Rect::from_min_max(outer.min, pos2(outer.right(), bottom)));
    result
}

/// Centers page content and the masthead in the same maximum width.
pub(crate) fn centered_page<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width().min(MAX_CONTENT_WIDTH);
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

/// Places widgets starting at the right edge of a row.
pub(crate) fn right_to_left<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), add)
        .inner
}

/// A frame that consumes the row's width even when its contents are smaller.
pub(crate) fn full_width_frame<R>(
    ui: &mut Ui,
    frame: Frame,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let content_width = ui.available_width() - frame.total_margin().sum().x;
    frame.show(ui, |ui| {
        ui.set_width(content_width);
        add(ui)
    })
}
