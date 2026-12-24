use beui_view::reactive::*;
use beui_view::types::{Pos2, Rect};

use super::{DockHostLayout, DockSnap, TabId, standing_in};

const SNAP_SLACK: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Snapped {
    snap: DockSnap,
    /// Where that put it, in the dock's coordinates, which a bar taking room moves with it.
    rect: Rect,
    restore: Rect,
}

fn same(left: Rect, right: Rect) -> bool {
    let near =
        |a: Pos2, b: Pos2| (a.x - b.x).abs() <= SNAP_SLACK && (a.y - b.y).abs() <= SNAP_SLACK;
    near(left.min, right.min) && near(left.max, right.max)
}

impl DockHostLayout {
    /// Only while the window stays at the snapped rect: moved or resized away, it is unsnapped with
    /// nothing to go back to.
    pub fn window_snap(&self, tab: TabId) -> Option<DockSnap> {
        let rect = self.own_rect(tab)?;
        self.snaps.with(|snaps| {
            snaps
                .get(&tab)
                .filter(|snapped| same(snapped.rect, rect))
                .map(|snapped| snapped.snap)
        })
    }

    /// Remembers the window's rect before the first snap for `unsnap_window`. `area` is in the dock's
    /// window points, as `window_rect`.
    pub(crate) fn snap_window(&self, tab: TabId, snap: DockSnap, area: Rect) {
        let Some(rect) = untrack(|| self.window_rect(tab)) else {
            return;
        };
        let restore = match untrack(|| self.window_snap(tab)) {
            Some(_) => self.kept_snap(tab).map_or(rect, |snapped| snapped.restore),
            None => rect,
        };
        let snapped = snap.rect(area.shrink(crate::unstyled::HANDLE_REACH));
        self.place_window(tab, snapped);
        self.snaps.update(|snaps| {
            snaps.insert(
                tab,
                Snapped {
                    snap,
                    rect: self.to_own(snapped),
                    restore,
                },
            );
        });
    }

    pub(crate) fn unsnap_window(&self, tab: TabId) -> bool {
        let snapped = untrack(|| self.window_snap(tab)).and_then(|_| self.kept_snap(tab));
        if self.kept_snap(tab).is_some() {
            self.snaps.update(|snaps| {
                snaps.remove(&tab);
            });
        }
        let Some(snapped) = snapped else {
            return false;
        };
        self.place_window(tab, snapped.restore);
        true
    }

    /// Snaps the windows that are snapped to what their areas are by now.
    pub(super) fn snap_again(&self) {
        let snaps = self.snaps.with(|snaps| {
            let tabs = snaps.keys().copied();
            tabs.filter_map(|tab| Some((tab, self.window_snap(tab)?)))
                .collect::<Vec<_>>()
        });
        for (tab, snap) in snaps {
            self.snap_in_area(tab, snap);
        }
    }

    pub(super) fn own_rect(&self, tab: TabId) -> Option<Rect> {
        self.state.with(|state| {
            let surface = state.find(standing_in(state, tab))?.surface;
            state.window_rect(surface)
        })
    }

    fn to_own(&self, rect: Rect) -> Rect {
        rect.translate(-self.area.get_untracked().min.to_vec2())
    }

    fn kept_snap(&self, tab: TabId) -> Option<Snapped> {
        self.snaps.with_untracked(|snaps| snaps.get(&tab).copied())
    }

    pub(super) fn place_window(&self, tab: TabId, rect: Rect) {
        let rect = self.to_own(rect);
        self.state.update(|state| {
            let Some(surface) = state
                .find(standing_in(state, tab))
                .map(|found| found.surface)
            else {
                return;
            };
            if state.window_rect(surface).is_some() {
                state.set_window_rect(surface, rect);
            }
        });
    }
}
