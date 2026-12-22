pub mod share;

use crate::painter::Painter;
use beui_types::layout::Direction;
use beui_types::{Pos2, Rect, Vec2, vec2};

use crate::document::Document;
use crate::node::Rects;
use beui_types::NodeId;

pub fn measure(doc: &mut Document, painter: &Painter, id: NodeId, available: Vec2) -> Vec2 {
    if !doc.arena.contains(id) {
        return Vec2::ZERO;
    }
    if let Some(size) = doc.measured(id, available) {
        doc.note_measured(true);
        return size;
    }
    doc.note_measured(false);
    let watermark = doc.arena.layout_revision;
    let element = doc.arena.take(id);
    let outer = doc.enter_measure(id);
    let outer_offer = doc.enter_offer();
    let measured = element.measure(doc, painter, available);
    let offer_dependent = doc.leave_offer(outer_offer);
    doc.leave_measure(outer);
    doc.arena.put_back(id, element);
    let size = doc.pixel_grid().snap_size(measured);
    doc.remember_measurement(id, available, size, offer_dependent, watermark);
    size
}

pub fn baseline(doc: &mut Document, painter: &Painter, id: NodeId, available: Vec2) -> Option<f32> {
    measure(doc, painter, id, available);
    if !doc.arena.contains(id) {
        return None;
    }
    if let Some(baseline) = doc.measured_baseline(id, available) {
        return baseline;
    }
    let watermark = doc.arena.layout_revision;
    let element = doc.arena.take(id);
    let outer = doc.enter_measure(id);
    let baseline = element.baseline(doc, painter, available);
    doc.leave_measure(outer);
    doc.arena.put_back(id, element);
    let baseline = baseline.map(|baseline| doc.pixel_grid().snap(baseline));
    doc.remember_baseline(id, available, baseline, watermark);
    baseline
}

pub fn min_width(doc: &mut Document, painter: &Painter, id: NodeId) -> f32 {
    if !doc.arena.contains(id) {
        return 0.0;
    }
    if let Some(width) = doc.measured_min_width(id) {
        return width;
    }
    let watermark = doc.arena.layout_revision;
    let element = doc.arena.take(id);
    let outer = doc.enter_measure(id);
    let width = element.min_width(doc, painter);
    doc.leave_measure(outer);
    doc.arena.put_back(id, element);
    let width = doc.pixel_grid().snap_up(width);
    doc.remember_min_width(id, width, watermark);
    width
}

/// `Element::least_length`, memoised per node, direction and cross length
/// (`FrameWork::least_lengths` counts nodes asked afresh, `reused_least_lengths`
/// answers reused). A node that does not say counts its natural length.
pub fn least_length(
    doc: &mut Document,
    painter: &Painter,
    id: NodeId,
    direction: Direction,
    cross: f32,
) -> f32 {
    if !doc.arena.contains(id) {
        return 0.0;
    }
    if let Some(least) = doc.measured_least_length(id, direction, cross) {
        doc.note_least_length(true);
        return least;
    }
    doc.note_least_length(false);
    let watermark = doc.arena.layout_revision;
    let element = doc.arena.take(id);
    let outer = doc.enter_measure(id);
    let least = element.least_length(doc, painter, direction, cross);
    doc.leave_measure(outer);
    doc.arena.put_back(id, element);
    let least = least.unwrap_or_else(|| {
        let natural = measure(doc, painter, id, direction.axes(f32::INFINITY, cross));
        direction.main(natural)
    });
    let least = doc.pixel_grid().snap_up(least);
    doc.remember_least_length(id, direction, cross, least, watermark);
    least
}

/// Lays `id` out where its parent placed it, `rect`, and past it by the insets it takes.
pub fn layout(doc: &mut Document, painter: &Painter, id: NodeId, rect: Rect, out: &Rects) {
    if !doc.arena.contains(id) {
        return;
    }
    let rect = doc.pixel_grid().snap_rect(rect);
    let taken = doc.arena.get(id).taken_insets();
    let reached = Rect::from_min_max(
        rect.min - taken.start(),
        rect.max + vec2(taken.right, taken.bottom),
    );
    lay_out_again(doc, painter, id, reached, out);
}

/// Lays `id` out at `rect`, where it was placed: any insets it takes included.
pub(crate) fn lay_out_again(
    doc: &mut Document,
    painter: &Painter,
    id: NodeId,
    rect: Rect,
    out: &Rects,
) {
    doc.note_placed(id);
    let state = painter.state();
    let own = painter.entered(id, rect);
    if doc.reuse_placement(id, rect, state, own.state(), out) {
        doc.note_placed_work(true);
        return;
    }
    doc.note_placed_work(false);
    let culled = doc.culls(id, rect.size(), own.state());
    doc.record_placement(id, rect, state, own.state(), out, culled);
    if culled {
        return;
    }
    let mut element = doc.arena.take(id);
    let frame = doc.enter_layout(id);
    let outer = painter.ctx().swap_space_read(false);
    let local = Rect::from_min_size(Pos2::ZERO, rect.size());
    element.layout(doc, &own, local, out);
    let reads = painter.ctx().swap_space_read(outer);
    doc.note_space_reads(id, reads, frame.base());
    doc.leave_layout(id, frame, out);
    doc.arena.put_back(id, element);
}

pub fn sizes_itself(doc: &Document, id: NodeId, axis: Direction) -> bool {
    doc.arena
        .try_get(id)
        .is_some_and(|element| element.sizes_itself(doc, axis))
}

pub fn stretched(
    doc: &mut Document,
    painter: &Painter,
    id: NodeId,
    rect: Rect,
    horizontal: bool,
    vertical: bool,
) -> Rect {
    let horizontal = horizontal && sizes_itself(doc, id, Direction::Horizontal);
    let vertical = vertical && sizes_itself(doc, id, Direction::Vertical);
    if !horizontal && !vertical {
        return rect;
    }
    let measured = measure(doc, painter, id, rect.size());
    let size = vec2(
        match horizontal {
            true => measured.x.min(rect.width()),
            false => rect.width(),
        },
        match vertical {
            true => measured.y.min(rect.height()),
            false => rect.height(),
        },
    );
    Rect::from_min_size(rect.min, size)
}
