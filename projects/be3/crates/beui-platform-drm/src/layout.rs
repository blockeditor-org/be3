use be_lib_geometry::touching;
use be_lib_geometry::{Pos2, Rect, Vec2, pos2, vec2};

use crate::rotation::{Rotation, Turn};

pub fn arrange(displays: &[((u32, u32), f32, Option<Pos2>)]) -> Vec<Rect> {
    let placing: Vec<(Vec2, Option<Pos2>)> = displays
        .iter()
        .map(|&(pixels, scale, at)| (points(pixels, scale), at))
        .collect();
    touching::arrange(&placing)
}

pub fn mirrored_scale(pixels: (u32, u32), shown: Vec2) -> f32 {
    let across = pixels.0 as f32 / shown.x.max(1.0);
    let down = pixels.1 as f32 / shown.y.max(1.0);
    across.min(down)
}

fn points((width, height): (u32, u32), scale: f32) -> Vec2 {
    vec2(width as f32 / scale, height as f32 / scale)
}

pub fn absolute(normalized: Pos2, rect: Rect, rotation: Rotation) -> Pos2 {
    let size = rect.size();
    let panel = rotation.panel_size(size);
    let on_panel = pos2(normalized.x * panel.x, normalized.y * panel.y);
    rect.min + rotation.to_picture(size, on_panel).to_vec2()
}

pub fn bounds(outputs: &[Rect]) -> Rect {
    outputs
        .iter()
        .copied()
        .reduce(|a, b| a.union(b))
        .unwrap_or(Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.0)))
}

pub fn clamp(position: Pos2, outputs: &[Rect]) -> Pos2 {
    if outputs.iter().any(|rect| inside(*rect, position)) {
        return position;
    }
    outputs
        .iter()
        .map(|rect| nearest(*rect, position))
        .min_by(|a, b| {
            let da = (*a - position).length();
            let db = (*b - position).length();
            da.total_cmp(&db)
        })
        .unwrap_or(position)
}

pub(crate) fn inside(rect: Rect, position: Pos2) -> bool {
    position.x >= rect.left()
        && position.y >= rect.top()
        && position.x < rect.right()
        && position.y < rect.bottom()
}

fn nearest(rect: Rect, position: Pos2) -> Pos2 {
    let last = |low: f32, high: f32| (high - 1.0).max(low);
    pos2(
        position
            .x
            .clamp(rect.left(), last(rect.left(), rect.right())),
        position
            .y
            .clamp(rect.top(), last(rect.top(), rect.bottom())),
    )
}

pub fn moved(position: Pos2, delta: Vec2, outputs: &[Rect]) -> Pos2 {
    let target = position + delta;
    if outputs.iter().any(|rect| inside(*rect, target)) {
        return target;
    }
    match outputs.iter().find(|rect| inside(**rect, position)) {
        Some(rect) => nearest(*rect, target),
        None => clamp(target, outputs),
    }
}

#[cfg(test)]
mod tests;
