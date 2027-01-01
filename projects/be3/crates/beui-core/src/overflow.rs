use std::fmt;

use crate::base::canvas::CanvasNode;
use crate::base::frame::FrameNode;
use crate::base::offset::OffsetNode;
use crate::base::overlay::OverlayNode;
use crate::document::Document;
use crate::node::{Rects, SpaceId};
use be_lib_stable_hash::HashMap;
use beui_types::Direction;
use beui_types::NodeId;
use beui_types::WindowId;
use beui_types::{Rect, Vec2};

const TOLERANCE: f32 = 1.0;
const EXACT: f32 = 0.01;
const OUTLINE_SEARCH: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OverflowKind {
    CutOff,
    Spills,
    RingCut,
}

#[derive(Clone, Debug)]
pub struct Overflow {
    pub node: NodeId,
    pub kind: OverflowKind,
    pub rect: Rect,
    pub bounds: Rect,
    pub path: String,
}

impl fmt::Display for Overflow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            OverflowKind::CutOff => "is cut off by a clip nothing scrolls",
            OverflowKind::Spills => "draws outside its own box",
            OverflowKind::RingCut => "has its outline cut by a clip while all of its box shows",
        };
        let rect = self.rect;
        let bounds = self.bounds;
        write!(
            f,
            "{} {what}: [{:.1},{:.1}]-[{:.1},{:.1}] against [{:.1},{:.1}]-[{:.1},{:.1}]",
            self.path,
            rect.min.x,
            rect.min.y,
            rect.max.x,
            rect.max.y,
            bounds.min.x,
            bounds.min.y,
            bounds.max.x,
            bounds.max.y,
        )
    }
}

/// How far the frames above a node translate it within the overlay it is in.
#[derive(Clone, Copy, Default)]
struct Moved {
    by: Vec2,
    layer: Option<NodeId>,
}

impl Document {
    /// What `overflows` finds, each with the window it is in, as a driver reads it: computed
    /// when asked, from the document as its last frame laid it out.
    pub fn window_overflows(&self) -> Vec<(WindowId, String)> {
        self.overflows()
            .iter()
            .map(|found| (self.window_of(found.node), found.to_string()))
            .collect()
    }

    pub fn overflows(&self) -> Vec<Overflow> {
        let mut found = Vec::new();
        let Some(root) = self.root() else {
            return found;
        };
        let viewport = self
            .viewport
            .as_ref()
            .map(|(_, rect, _)| self.with_insets(WindowId::MAIN, *rect));
        // How far the frames above each node translate it, and the overlay it is in,
        // so a clip is checked moved with whatever moved its content under it: a toast
        // or page sliding under a clip is in motion, not cut off. An overlay is placed
        // afresh, so what moves the page it is anchored in does not move it. An edge moved to where
        // it shows is not cut off either.
        let mut shifts: HashMap<NodeId, Moved> = HashMap::default();
        let mut pending = vec![(root, false, viewport, Moved::default())];
        while let Some((id, parent_cut, viewport, shift)) = pending.pop() {
            if !self.arena.contains(id) {
                continue;
            }
            shifts.insert(id, shift);
            let Some(rect) = self.rects.get(&id) else {
                continue;
            };
            let bounds = self.reachable(id, viewport, shift, &shifts);
            let cut = rect.is_positive() && !within(rect, bounds) && {
                let window = viewport.map(|viewport| viewport.translate(-shift.by));
                let shown = self.shown_area(id);
                let shown = window.map_or(shown, |window| shown.intersect(window));
                !within(rect, bounds.union(shown))
            };
            if cut && !parent_cut {
                found.push(self.overflow(id, OverflowKind::CutOff, rect, bounds));
            }
            if let Some(outlined) = self.arena.get(id).outline(self.pixel_grid(), rect) {
                let shown = self.shown_area(id);
                if contains(shown, outlined.inner) && !contains(shown, outlined.outer) {
                    found.push(self.overflow(id, OverflowKind::RingCut, outlined.outer, shown));
                }
            }
            let frame = self.arena.kind_of::<FrameNode>(id);
            let unseen = frame.is_some_and(|it| self.arena.get_as(it).shows_nothing());
            if unseen || self.is_culled(id) {
                continue;
            }
            if let Some(ink) = self.arena.get(id).ink() {
                let ink = ink
                    .scaled(self.rects.scale_of(&id))
                    .translate(rect.min.to_vec2());
                if ink.is_positive() && !within(ink, rect) {
                    found.push(self.overflow(id, OverflowKind::Spills, ink, rect));
                }
            }
            let viewport = self.viewport_inside(id, viewport);
            let shift = match self.arena.kind_of::<OverlayNode>(id) {
                Some(_) => Moved {
                    by: Vec2::ZERO,
                    layer: Some(id),
                },
                None => Moved {
                    by: shift.by + self.moved(id),
                    layer: shift.layer,
                },
            };
            for child in self.arena.get(id).live_children() {
                pending.push((child, cut, viewport, shift));
            }
        }
        found
    }

    fn shown_area(&self, id: NodeId) -> Rect {
        self.rects
            .clips_above(&id)
            .into_iter()
            .fold(Rect::EVERYTHING, |shown, (_, clip)| shown.intersect(clip))
    }

    pub(crate) fn outlined_extent(&self, rects: &Rects, id: NodeId) -> Option<Rect> {
        let mut extent = rects.get(&id)?;
        let grid = self.pixel_grid_in(self.window_of(id));
        let mut pending = vec![id];
        let mut visited = 0;
        while let Some(node) = pending.pop() {
            visited += 1;
            if visited > OUTLINE_SEARCH || !self.arena.contains(node) {
                break;
            }
            let element = self.arena.get(node);
            if let Some(outlined) = rects
                .get(&node)
                .and_then(|rect| element.outline(grid, rect))
            {
                extent = extent.union(outlined.outer);
            }
            pending.extend(element.live_children());
        }
        Some(extent)
    }

    fn viewport_inside(&self, id: NodeId, viewport: Option<Rect>) -> Option<Rect> {
        if let Some(overlay) = self.arena.kind_of::<OverlayNode>(id) {
            return self.arena.get_as::<OverlayNode>(overlay).placed_in;
        }
        let moved = self.moved(id);
        viewport.map(|viewport| viewport.translate(moved))
    }

    /// How far a frame translates what is inside it.
    fn moved(&self, id: NodeId) -> Vec2 {
        match self.arena.kind_of::<FrameNode>(id) {
            Some(frame) => self
                .arena
                .get_as::<FrameNode>(frame)
                .moved(self.pixel_grid()),
            None => Vec2::ZERO,
        }
    }

    fn reachable(
        &self,
        id: NodeId,
        viewport: Option<Rect>,
        shift: Moved,
        shifts: &HashMap<NodeId, Moved>,
    ) -> Rect {
        let mut bounds = Rect::EVERYTHING;
        let (mut free_x, mut free_y) = (false, false);
        let clips = self
            .rects
            .clips_above(&id)
            .into_iter()
            .map(|(space, clip)| {
                // Moved by the frames between the clip and the node, which moved the node
                // and not the clip.
                let between = shifts
                    .get(&space.node())
                    .filter(|above| above.layer == shift.layer)
                    .map_or(Vec2::ZERO, |above| {
                        shift.by - above.by - self.moved(space.node())
                    });
                (space, clip.translate(between))
            });
        let viewport = viewport.map(|rect| (SpaceId::of(id), rect));
        for (space, clip) in clips.chain(viewport) {
            let (x, y) = self.scrolls(space);
            free_x |= x;
            free_y |= y;
            let mut clip = clip;
            if free_x {
                clip.min.x = f32::NEG_INFINITY;
                clip.max.x = f32::INFINITY;
            }
            if free_y {
                clip.min.y = f32::NEG_INFINITY;
                clip.max.y = f32::INFINITY;
            }
            bounds = bounds.intersect(clip);
        }
        bounds
    }

    fn scrolls(&self, space: SpaceId) -> (bool, bool) {
        let host = space.node();
        if !self.arena.contains(host) {
            return (false, false);
        }
        if space.slot() == 0 {
            // What a frame cuts off, it was told to.
            let frame = self
                .arena
                .parent(host)
                .and_then(|parent| self.arena.kind_of::<FrameNode>(parent));
            let clips = frame.is_some_and(|frame| self.arena.get_as(frame).clip);
            return (clips, clips);
        }
        let element = self.arena.get(host).as_any();
        if let Some(offset) = element.downcast_ref::<OffsetNode>() {
            return match offset.direction {
                Direction::Horizontal => (true, false),
                Direction::Vertical => (false, true),
            };
        }
        match element.downcast_ref::<CanvasNode>() {
            Some(canvas) => (canvas.pans() || canvas.scrolls_across(), canvas.pans()),
            None => (false, false),
        }
    }

    fn overflow(&self, id: NodeId, kind: OverflowKind, rect: Rect, bounds: Rect) -> Overflow {
        Overflow {
            node: id,
            kind,
            rect,
            bounds,
            path: self.node_path(id),
        }
    }

    pub(crate) fn node_path(&self, id: NodeId) -> String {
        let mut parts = Vec::new();
        let mut current = Some(id);
        while let Some(node) = current {
            if !self.arena.contains(node) || parts.len() > 64 {
                break;
            }
            let mut part = self.node_kind(node).to_string();
            if let Some(detail) = self
                .node_detail(node)
                .filter(|_| self.node_kind(node) != "portal")
            {
                let detail: String = detail.chars().take(40).collect();
                part.push_str(&format!(" {detail:?}"));
            }
            let ids = self.node_test_ids(node);
            if !ids.is_empty() {
                part.push_str(&format!(" #{}", ids.join(" #")));
            }
            parts.push(part);
            current = self.arena.parent(node);
        }
        let mut shown: Vec<&str> = parts.iter().take(3).map(String::as_str).collect();
        let named = parts.iter().skip(3).find(|part| part.contains(" #"));
        if parts.len() > 3 {
            shown.push("…");
        }
        if let Some(named) = named {
            shown.push(named);
        }
        shown.join(" < ")
    }
}

fn within(inner: Rect, outer: Rect) -> bool {
    let outer = outer.expand(TOLERANCE);
    inner.min.x >= outer.min.x
        && inner.min.y >= outer.min.y
        && inner.max.x <= outer.max.x
        && inner.max.y <= outer.max.y
}

fn contains(outer: Rect, inner: Rect) -> bool {
    let outer = outer.expand(EXACT);
    inner.min.x >= outer.min.x
        && inner.min.y >= outer.min.y
        && inner.max.x <= outer.max.x
        && inner.max.y <= outer.max.y
}
