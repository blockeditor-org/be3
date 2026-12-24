//! Where new windows open that declare no place of their own (`DockWindowOpening`).
use beui_view::reactive::*;
use beui_view::types::{Pos2, Rect, Vec2, vec2};

use super::{DockHostLayout, DockSnap, DockWindowOpening};
use crate::unstyled::HANDLE_REACH;

const ORIGIN: f32 = 80.0;
const STEP: f32 = 32.0;
const STEPS: usize = 8;

/// Where a window of `size` opens in `work`: down a cascade, at its first step none of `taken` is
/// at. The cascade starts nearer the corner where that spares the window's size, and has only the
/// steps that do. One that fits at none goes down the first half of `work`, no larger than what is
/// left of it from there.
fn cascaded(size: Vec2, work: Rect, taken: &[Pos2]) -> Rect {
    let free = work.size() - size;
    let start = vec2(free.x.clamp(0.0, ORIGIN), free.y.clamp(0.0, ORIGIN));
    let fits = free.x >= 0.0 && free.y >= 0.0;
    let room = match fits {
        true => free - start,
        false => work.size() * 0.5 - start,
    };
    let steps = (room.x.min(room.y).max(0.0) / STEP) as usize + 1;
    let steps = steps.min(STEPS);
    let at = |step: usize| work.min + start + Vec2::splat(step as f32 * STEP);
    let open = (0..steps).find(|step| {
        let at = at(*step);
        taken.iter().all(|taken| taken.distance(at) >= STEP / 2.0)
    });
    let at = at(open.unwrap_or(taken.len() % steps));
    Rect::from_min_size(at, size.min(work.max - at))
}

impl DockHostLayout {
    /// Places the windows just added, once it is laid out: on the first display, or filling it
    /// where one says so, or where an upright one is narrower than the window.
    pub(super) fn open_windows(&self) {
        let opening = self.opening.get();
        if opening.is_empty() {
            return;
        }
        let areas = self.areas();
        let Some(area) = areas.first().filter(|area| area.work.is_positive()) else {
            return;
        };
        let work = area.work.shrink(HANDLE_REACH);
        self.opening.set(Vec::new());
        for (surface, opens) in opening {
            let corner = self.area.get_untracked().min.to_vec2();
            let placed = self.state.with_untracked(|state| {
                let tab = *state.surface_tabs(surface).first()?;
                let others = state.shown_windows().into_iter();
                let taken: Vec<Pos2> = others
                    .filter(|other| *other != surface)
                    .filter_map(|other| Some(state.window_rect(other)?.min + corner))
                    .collect();
                Some((tab, cascaded(opens.rect().size(), work, &taken)))
            });
            let Some((tab, rect)) = placed else {
                continue;
            };
            self.place_window(tab, rect);
            let upright = work.height() > work.width();
            let fills = matches!(opens, DockWindowOpening::Filling(_))
                || upright && opens.rect().width() > work.width();
            if fills {
                self.snap_window(tab, DockSnap::Fill, area.work);
            }
        }
    }
}

#[cfg(test)]
mod tests;
