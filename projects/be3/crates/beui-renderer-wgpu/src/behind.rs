//! Bringing a target up to date with the frame it is drawn. A surface is drawn on two textures in
//! turn, so the one drawn next lacks what the last frame changed. What a scroll moved is copied
//! from the one shown, and the rest is painted with what this frame damaged (`Renderer::draw_onto`).

use beui_core::pixels::Shift;
use beui_types::{Rect, pos2, vec2};

/// What the texture drawn next lacks of the one shown.
#[derive(Clone, Copy)]
pub struct Behind<'a> {
    pub shown: &'a wgpu::Texture,
    /// Where the two differ, in pixels (`[x, y, width, height]`).
    pub lacks: &'a [[u32; 4]],
}

/// What is copied of `shift`: nothing where `painted` is painted over it.
pub(crate) fn copies(
    Shift { from, to }: Shift,
    painted: &[[u32; 4]],
) -> impl Iterator<Item = Shift> {
    uncovered(to, painted).map(move |part @ [x, y, width, height]| Shift {
        from: [from[0] + (x - to[0]), from[1] + (y - to[1]), width, height],
        to: part,
    })
}

/// The parts of `rect` that none of `covers` covers.
pub(crate) fn uncovered(
    rect: [u32; 4],
    covers: &[[u32; 4]],
) -> impl Iterator<Item = [u32; 4]> + use<> {
    let covers: Vec<Rect> = covers.iter().copied().map(area).collect();
    area(rect).subtract(&covers).into_iter().map(|part| {
        [part.min.x, part.min.y, part.width(), part.height()].map(|pixels| pixels as u32)
    })
}

fn area([x, y, width, height]: [u32; 4]) -> Rect {
    Rect::from_min_size(pos2(x as f32, y as f32), vec2(width as f32, height as f32))
}
