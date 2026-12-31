use beui_core::painter::Painter;
use beui_types::Color32;
use beui_types::FontId;
use beui_types::{Pos2, Rect, pos2, vec2};

use beui_components_styled::Radius;
use beui_components_styled::Theme;
use beui_core::document::Document;
use beui_types::NodeId;

use super::tree;
use beui_components_styled::TextSize;

const HIGHLIGHT: Color32 = Color32::from_rgba_unmultiplied(82, 137, 255, 56);
const OUTLINE_WIDTH: f32 = 1.0;
const FLASH_FILL: f32 = 48.0;
const FLASH_OUTLINE: f32 = 220.0;
const LABEL_PADDING: f32 = 4.0;
const LABEL_GAP: f32 = 2.0;

pub fn hit(target: &Document, pos: Pos2) -> Option<NodeId> {
    let root = target.root()?;
    deepest(target, root, pos)
}

fn deepest(target: &Document, id: NodeId, pos: Pos2) -> Option<NodeId> {
    let rect = target.node_rect(id)?;
    if !rect.contains(pos) {
        return None;
    }
    target
        .children(id)
        .into_iter()
        .rev()
        .find_map(|child| deepest(target, child, pos))
        .or(Some(id))
}

pub fn highlight(painter: &Painter, target: &Document, id: NodeId, scale: f32) {
    let Some(rect) = target.node_rect(id).map(|rect| rect.scaled(scale)) else {
        return;
    };
    painter.rect_filled(rect, 0.0, HIGHLIGHT);
    painter.rect_stroke(rect, 0.0, OUTLINE_WIDTH, Theme::DARK.accent);
    label(painter, rect, &tree::label(target, id));
}

/// A place a carried item can land in, outlined; filled when it is the one chosen.
pub fn place(painter: &Painter, rect: Rect, chosen: bool) {
    if chosen {
        painter.rect_filled(rect, 0.0, HIGHLIGHT);
    }
    painter.rect_stroke(rect, 0.0, OUTLINE_WIDTH, Theme::DARK.accent);
}

/// The zone the pointer must be in for a place to be chosen.
pub fn zone(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, faded(Theme::DARK.accent, FLASH_FILL / 2.0));
}

/// Where a carried item draws now.
pub fn carried(painter: &Painter, rect: Rect) {
    painter.rect_stroke(rect, 0.0, OUTLINE_WIDTH, Theme::DARK.text_muted);
}

pub fn flash(painter: &Painter, rect: Rect, color: Color32, remaining: f32) {
    if !rect.is_positive() {
        return;
    }
    painter.rect_filled(rect, 0.0, faded(color, remaining * FLASH_FILL));
    flash_outline(painter, rect, color, remaining);
}

pub fn flash_outline(painter: &Painter, rect: Rect, color: Color32, remaining: f32) {
    if !rect.is_positive() {
        return;
    }
    painter.rect_stroke(
        rect,
        0.0,
        OUTLINE_WIDTH,
        faded(color, remaining * FLASH_OUTLINE),
    );
}

fn faded(color: Color32, alpha: f32) -> Color32 {
    let [red, green, blue, _] = color.to_array();
    Color32::from_rgba_unmultiplied(red, green, blue, alpha.round().clamp(0.0, 255.0) as u8)
}

fn label(painter: &Painter, rect: Rect, text: &str) {
    let galley = painter.layout(text, FontId::monospace(TextSize::Small.px()), f32::INFINITY);
    let size = galley.size() + vec2(LABEL_PADDING, LABEL_PADDING) * 2.0;
    let clip = painter.clip_rect();
    let above = rect.top() - LABEL_GAP - size.y;
    let top = if above >= clip.top() {
        above
    } else {
        rect.top() + LABEL_GAP
    };
    let left = rect.left().min(clip.right() - size.x).max(clip.left());
    let box_rect = Rect::from_min_size(pos2(left, top), size);
    painter.rect_filled(box_rect, Radius::Inner.px(), Theme::DARK.accent);
    painter.galley(
        box_rect.min + vec2(LABEL_PADDING, LABEL_PADDING),
        galley,
        Theme::DARK.on_accent,
    );
}
