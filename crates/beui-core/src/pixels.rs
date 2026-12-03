//! Rects of pixels on a target, as `[left, top, right, bottom]`, and what a copy of a move
//! (`Moved`) takes and where it lands, which every presenter of a move works out alike.

use crate::frame_output::Moved;
use beui_types::{Rect, Vec2};

/// `rect` in points as pixels at `factor`, each edge rounded, moved by `origin` pixels.
pub fn pixels(rect: Rect, factor: f32, origin: [f32; 2]) -> [f32; 4] {
    [
        (rect.min.x * factor).round() + origin[0],
        (rect.min.y * factor).round() + origin[1],
        (rect.max.x * factor).round() + origin[0],
        (rect.max.y * factor).round() + origin[1],
    ]
}

/// Where `left` and `right` overlap: empty (its right or bottom at or before its left or top)
/// when they do not.
pub fn overlap(left: [f32; 4], right: [f32; 4]) -> [f32; 4] {
    [
        left[0].max(right[0]),
        left[1].max(right[1]),
        left[2].min(right[2]),
        left[3].min(right[3]),
    ]
}

/// `rect` moved by `by` pixels.
pub fn translated(rect: [f32; 4], by: [f32; 2]) -> [f32; 4] {
    [
        rect[0] + by[0],
        rect[1] + by[1],
        rect[2] + by[0],
        rect[3] + by[1],
    ]
}

/// What a shift copies on a target: the pixels it takes and where they land, each
/// `[x, y, width, height]` and the same size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shift {
    pub from: [u32; 4],
    pub to: [u32; 4],
}

/// What a copy of `moved` takes on a target of `size` pixels, for a renderer drawing at `origin`
/// within `bounds`: the part that stays on the target (and in its bounds) both before and after
/// the move, by `moved.by` rounded to whole pixels. Nothing when no such part is left.
pub fn shift_on(
    size: (u32, u32),
    origin: Vec2,
    bounds: Option<[u32; 4]>,
    moved: Moved,
    pixels_per_point: f32,
) -> Option<Shift> {
    let whole = [0.0, 0.0, size.0 as f32, size.1 as f32];
    let by = [
        (moved.by.x * pixels_per_point).round(),
        (moved.by.y * pixels_per_point).round(),
    ];
    let mut from = overlap(
        translated(
            pixels(moved.from, pixels_per_point, [0.0; 2]),
            [-origin.x, -origin.y],
        ),
        whole,
    );
    from = overlap(from, translated(whole, [-by[0], -by[1]]));
    if let Some([left, top, width, height]) = bounds {
        let bounds = [
            left as f32,
            top as f32,
            (left + width) as f32,
            (top + height) as f32,
        ];
        from = overlap(overlap(from, bounds), translated(bounds, [-by[0], -by[1]]));
    }
    let [left, top, right, bottom] = from;
    if left >= right || top >= bottom {
        return None;
    }
    let [width, height] = [(right - left) as u32, (bottom - top) as u32];
    Some(Shift {
        from: [left as u32, top as u32, width, height],
        to: [(left + by[0]) as u32, (top + by[1]) as u32, width, height],
    })
}
