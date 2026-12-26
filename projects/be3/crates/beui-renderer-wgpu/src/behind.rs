//! Bringing a target up to date before a frame is painted on it. A surface is drawn on two
//! textures in turn, so the one drawn next lacks what the last frame changed. That is copied from
//! the one shown, as is what a scroll moved, and only what this frame damaged is painted.

use beui_core::frame_output::Moved;
use beui_core::pixels::{Shift, shift_on};
use beui_types::{Rect, Vec2, pos2, vec2};

/// What the texture drawn next lacks of the one shown.
#[derive(Clone, Copy)]
pub struct Behind<'a> {
    pub shown: &'a wgpu::Texture,
    /// Where the two differ, in pixels (`[x, y, width, height]`).
    pub lacks: &'a [[u32; 4]],
}

/// What is copied from the texture shown to the next one: what `shift` moved to where it lands,
/// and what the next one `lacks` in place, but nothing where `painted` is painted over it.
pub(crate) fn copies(shift: Option<Shift>, lacks: &[[u32; 4]], painted: &[[u32; 4]]) -> Vec<Shift> {
    let mut over = painted.to_vec();
    let mut copies = Vec::new();
    if let Some(Shift { from, to }) = shift {
        for [x, y, width, height] in uncovered(to, &over) {
            copies.push(Shift {
                from: [from[0] + (x - to[0]), from[1] + (y - to[1]), width, height],
                to: [x, y, width, height],
            });
        }
        over.push(to);
    }
    for lacked in lacks {
        copies.extend(uncovered(*lacked, &over).map(|part| Shift {
            from: part,
            to: part,
        }));
        over.push(*lacked);
    }
    copies
}

/// The parts of `rect` that none of `covers` covers.
fn uncovered(rect: [u32; 4], covers: &[[u32; 4]]) -> impl Iterator<Item = [u32; 4]> {
    let covers: Vec<Rect> = covers.iter().copied().map(area).collect();
    area(rect).subtract(&covers).into_iter().map(|part| {
        [part.min.x, part.min.y, part.width(), part.height()].map(|pixels| pixels as u32)
    })
}

fn area([x, y, width, height]: [u32; 4]) -> Rect {
    Rect::from_min_size(pos2(x as f32, y as f32), vec2(width as f32, height as f32))
}

impl Behind<'_> {
    /// Copies what `target` needs of the texture shown before `painted` is painted on it, and
    /// returns where that shows what `moved` moved, which changed.
    pub(crate) fn bring_up(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        (moved, origin, bounds): (Option<Moved>, Vec2, Option<[u32; 4]>),
        pixels_per_point: f32,
        painted: &[[u32; 4]],
    ) -> Vec<[u32; 4]> {
        let size = (target.width(), target.height());
        let shift = moved.and_then(|moved| shift_on(size, origin, bounds, moved, pixels_per_point));
        let copies = copies(shift, self.lacks, painted);
        for Shift { from, to } in &copies {
            encoder.copy_texture_to_texture(
                crate::at(self.shown, from[0], from[1]),
                crate::at(target, to[0], to[1]),
                wgpu::Extent3d {
                    width: from[2],
                    height: from[3],
                    depth_or_array_layers: 1,
                },
            );
        }
        let moved = copies.into_iter().filter(|copy| copy.from != copy.to);
        moved.map(|copy| copy.to).collect()
    }
}
