use std::any::Any;
use std::cell::Cell;
use std::ops::ControlFlow;

use crate::painter::Painter;
use beui_types::{Direction, Sticky};
use beui_types::{Rect, Sides, Vec2, pos2, vec2};

use crate::base::canvas::CanvasNode;
use crate::base::list::ListNode;
use crate::document::Document;
use crate::node::{Element, NodeOf, Rects, ScrollAnchor, SpaceId};
use beui_tree::callback::Callback;
use beui_types::{JumpFrame, NodeId, OffsetMove};

use beui_types::ScrollPosition;

/// What a frame keeps in place through its layouts, which settle as it is chosen once: nothing is
/// taken back up once it is let go.
enum Kept {
    /// The first thing shown, after all that it is in, outermost first, and how far the frame has
    /// moved it on. The innermost still there is held, as a row may be laid out anew for those that
    /// come in above it.
    Shown {
        anchors: Vec<OffsetAnchor>,
        applied: f32,
    },
    /// The node revealed in the frame, which stays in view. A part of one does not: it is where
    /// the node's length put it as it was asked for, which a list's estimates of its rows change.
    Revealed(NodeId, OffsetMove),
}

/// What a scroll or a canvas is to bring into view.
pub(crate) struct Reveal {
    pub target: NodeId,
    pub part: Option<Rect>,
    pub how: OffsetMove,
}

struct OffsetAnchor {
    id: NodeId,
    /// Where it starts in the content, but for the translations of the frames it is in, which
    /// move what is drawn and not where the reader is.
    start: f32,
}

pub struct OffsetNode {
    pub direction: Direction,
    pub child: Option<NodeId>,
    /// The scroll the Offset is steered to: what layout places its content by, and what
    /// layout may change again after placing it (holding an anchor, revealing a focused node,
    /// snapping to the end), for the next layout to apply. It is not where the content was
    /// placed, so code outside the Offset does not read it for that.
    pub offset: f32,
    pub fits: bool,
    pub position: Option<ScrollPosition>,
    anchored: bool,
    /// What the frame whose number it has keeps in place through its layouts.
    kept: Option<(u64, Kept)>,
    /// The item the last layout showed first after where rows are missing (`Sizing::rows_missing`),
    /// which is held once they come in, even if what stood in for them went as they did.
    past_missing: Option<NodeId>,
    pub on_change: Callback<ScrollPosition>,
    pub on_steer: Callback<()>,
    pub reported: Option<ScrollPosition>,
    /// Whether it shows how it went to a place someone asked to see.
    pub(crate) jumps: bool,
    /// How far the content was from the start when it was last drawn, but for a jump.
    pub(crate) drawn: Cell<Vec2>,
    pub follows_end: bool,
    pinned: bool,
    to_end: bool,
    reached_end: Option<u64>,
    /// The shift the last layout applied to the content (minus `offset`, snapped to the pixel
    /// grid, in the Offset's own space).
    translation: Vec2,
    host: Option<NodeId>,
}

impl OffsetNode {
    pub fn new(child: NodeId) -> Self {
        Self {
            direction: Direction::Vertical,
            child: Some(child),
            offset: 0.0,
            fits: false,
            position: None,
            anchored: false,
            kept: None,
            past_missing: None,
            on_change: Callback::empty(),
            on_steer: Callback::empty(),
            reported: None,
            jumps: true,
            drawn: Cell::new(Vec2::ZERO),
            follows_end: false,
            pinned: true,
            to_end: false,
            reached_end: None,
            translation: Vec2::ZERO,
            host: None,
        }
    }

    fn content_length(&self, doc: &mut Document, painter: &Painter, main: f32, cross: f32) -> f32 {
        let Some(child) = self.child else {
            return 0.0;
        };
        let natural = self.direction.main(crate::layout::measure(
            doc,
            painter,
            child,
            self.direction.axes(f32::INFINITY, cross),
        ));
        if natural <= main {
            return natural;
        }
        crate::layout::least_length(doc, painter, child, self.direction, cross)
            .max(main)
            .min(natural)
    }

    fn snaps_to_end(&self) -> bool {
        self.pinned && (self.follows_end || self.to_end)
    }

    fn end(&self, main: f32, content: f32) -> f32 {
        let past = self
            .position
            .filter(|_| !self.to_end)
            .map_or(0.0, |position| {
                (self.offset - position.max_offset()).max(0.0)
            });
        (content - main).max(0.0) + past
    }

    fn moved_to(&mut self, value: f32) {
        let back = value < self.offset;
        self.offset = value;
        self.to_end = false;
        self.pinned = self.position.is_none_or(|position| {
            let end = position.max_offset();
            value >= end || (!back && value >= end - END_SLACK)
        });
    }

    fn settled(&self, main: f32, content: f32, covered: (f32, f32)) -> ScrollPosition {
        ScrollPosition {
            offset: self.offset,
            content,
            viewport: main,
            covered,
        }
    }

    fn place(
        &mut self,
        doc: &mut Document,
        painter: &Painter,
        rect: Rect,
        out: &Rects,
        position: ScrollPosition,
        host: NodeId,
    ) {
        let offset = doc.pixel_grid().snap(position.offset);
        self.translation = self.direction.axes(-offset, 0.0);
        self.host = Some(host);
        let entered = doc.enter_space(host, 1, painter, self.translation, rect, out);
        let start = self.direction.main(rect.min.to_vec2());
        if let Some(child) = self.child {
            let placed = item_rect(
                self.direction,
                rect,
                start,
                position.content.max(position.viewport),
            );
            let placed = crate::layout::stretched(
                doc,
                &entered,
                child,
                placed,
                self.direction == Direction::Vertical,
                self.direction == Direction::Horizontal,
            );
            crate::layout::layout(doc, &entered, child, placed, out);
        }
    }

    fn content_start(&self, out: &Rects, host: NodeId, id: NodeId) -> Option<f32> {
        let rect = out.get(&id)?;
        let space = out.transform(Some(SpaceId::inside(host, 1)));
        Some(self.direction.main(space.local_pos(rect.min).to_vec2()))
    }

    fn unanchor(&mut self) {
        self.anchored = false;
        self.kept = None;
    }

    /// Picks what this frame keeps in place, in its first layout.
    fn keep(&mut self, doc: &Document, out: &Rects, host: NodeId, snapping: bool) {
        let frame = doc.layout_frame();
        if self.kept.as_ref().is_some_and(|(kept, _)| *kept == frame) {
            return;
        }
        let anchors = match snapping {
            true => Vec::new(),
            false => self.anchor(doc, out, host).0,
        };
        let applied = 0.0;
        self.kept = Some((frame, Kept::Shown { anchors, applied }));
    }

    /// How far what was shown has moved since the frame's last layout.
    fn drift(&mut self, doc: &Document, out: &Rects, host: NodeId) -> f32 {
        let mut kept = self.kept.take();
        let mut moved = 0.0;
        if let Some((_, Kept::Shown { anchors, applied })) = &mut kept {
            while let Some(anchor) = anchors.last() {
                let start = self.content_start(out, host, anchor.id);
                if let Some(start) = start.filter(|_| doc.contains(anchor.id)) {
                    let within = self.moved_within(doc, host, anchor.id);
                    let drift = start - within - anchor.start;
                    moved = drift - std::mem::replace(applied, drift);
                    break;
                }
                anchors.pop();
            }
        }
        self.kept = kept;
        moved
    }

    /// How far what `node` is in, up to `host`, moves it along: each frame's translation, and the
    /// padding it is laid in.
    fn moved_within(&self, doc: &Document, host: NodeId, node: NodeId) -> f32 {
        let mut moved = 0.0;
        let mut above = doc.arena.parent(node);
        for _ in 0..ANCHOR_DEPTH {
            let Some(node) = above.filter(|above| *above != host) else {
                break;
            };
            let element = doc.arena.get(node);
            let by = element.scroll_anchor_shift().unwrap_or(Vec2::ZERO);
            moved += self.direction.main(by + element.scroll_anchor_inset());
            above = doc.arena.parent(node);
        }
        moved
    }

    /// How far from its place the frames around `node`, up to `host`, draw it, as one gliding there
    /// is: a scroll that went after it there would leave its place, and lose it again.
    fn drawn_off(&self, doc: &Document, host: NodeId, node: NodeId) -> f32 {
        let mut off = 0.0;
        let mut above = doc.arena.parent(node);
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            let Some(node) = above.filter(|above| *above != host) else {
                break;
            };
            let by = doc.arena.get(node).scroll_anchor_shift();
            off += self.direction.main(by.unwrap_or(Vec2::ZERO));
            above = doc.arena.parent(node);
        }
        off
    }

    /// How far in from the start edge and from the end what sticks there in the lists around `node`,
    /// up to `host`, lies over it once it is scrolled to.
    fn stuck_over(&self, doc: &Document, out: &Rects, host: NodeId, node: NodeId) -> (f32, f32) {
        let scale = out.transform(Some(SpaceId::inside(host, 1))).scale;
        let (mut over, mut child) = ((0.0f32, 0.0f32), node);
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            let Some(parent) = doc.arena.parent(child).filter(|above| *above != host) else {
                break;
            };
            let element = doc.arena.get(parent).as_any();
            if let Some(scroll) = element.downcast_ref::<OffsetNode>() {
                // What sticks in there sticks to its edge, not to this one's.
                over = if scroll.direction == self.direction {
                    (0.0, 0.0)
                } else {
                    over
                };
            }
            if let Some(list) = element.downcast_ref::<ListNode>() {
                for (stuck, edge) in list.sticking_over(child, self.direction) {
                    let size = out.get(&stuck).map_or(Vec2::ZERO, |rect| rect.size());
                    let length = self.direction.main(size) / scale;
                    match edge {
                        Sticky::Start => over.0 = over.0.max(length),
                        Sticky::End => over.1 = over.1.max(length),
                    }
                }
            }
            child = parent;
        }
        over
    }

    /// Whether a scroll within this one that holds what is to be revealed moved in this layout, which
    /// left what `Document` was told of to invalidate past the first `before`.
    fn revealed_moves(&self, doc: &Document, host: NodeId, before: usize) -> bool {
        let kept = match &self.kept {
            Some((_, Kept::Revealed(target, _))) => Some(*target),
            _ => None,
        };
        let asked = doc.reveals.get(&host).map(|reveal| reveal.target);
        let Some(target) = asked.or(kept) else {
            return false;
        };
        doc.enclosing_viewers(target)
            .iter()
            .take_while(|viewer| **viewer != host)
            .any(|viewer| doc.invalidated[before..].contains(viewer))
    }

    /// How far to go on from `offset` to show what is to be revealed, and how. The rest of the frame's
    /// layouts keep that in view instead of keeping in place what was shown.
    fn revealed(
        &mut self,
        doc: &mut Document,
        out: &Rects,
        host: NodeId,
        position: ScrollPosition,
        offset: f32,
        snapping: bool,
    ) -> Option<(f32, OffsetMove)> {
        let kept = match &self.kept {
            Some((_, Kept::Revealed(target, how))) => Some(Reveal {
                target: *target,
                part: None,
                how: *how,
            }),
            _ => None,
        };
        let Reveal { target, part, how } = doc.take_reveal(host).or(kept)?;
        let keeps = match part {
            None => Kept::Revealed(target, how),
            Some(_) => Kept::Shown {
                anchors: Vec::new(),
                applied: 0.0,
            },
        };
        self.kept = Some((doc.layout_frame(), keeps));
        // Until it has a room to show anything in, nothing it could go to shows more.
        if position.viewport <= 0.0 {
            return None;
        }
        let mut shown = Some(target);
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            match shown {
                Some(node) if node == host => return None,
                Some(node) if out.contains_key(&node) => break,
                Some(node) => shown = doc.arena.parent(node),
                None => return None,
            }
        }
        let node = shown?;
        let start = self.content_start(out, host, node)? - self.drawn_off(doc, host, node);
        let rect = out.get(&node)?;
        let extent = doc.outlined_extent(out, node).unwrap_or(rect);
        let scale = out.transform(Some(SpaceId::inside(host, 1))).scale;
        let (start, end) = match part.filter(|_| node == target) {
            // A part of the node: its fractions of the node's length along the axis.
            Some(part) => {
                let length = self.direction.main(rect.size()) / scale;
                (
                    start + length * self.direction.main(part.min.to_vec2()),
                    start + length * self.direction.main(part.max.to_vec2()),
                )
            }
            None => (
                start - self.direction.main(rect.min - extent.min) / scale,
                start + self.direction.main(extent.max - rect.min) / scale,
            ),
        };
        let (before, after) = doc.offset_insets(host).along(self.direction);
        let over = self.stuck_over(doc, out, host, node);
        let before = before + over.0;
        // Not past the end, which it would be taken back from: a focus ring may reach over that.
        let end = (end + after + over.1).min(position.content.max(offset + position.viewport));
        let shown = revealed_offset(start - before, end, offset, position.viewport);
        // At the end it is snapped to, what is as near as counts as the end is shown, or the next
        // layout would snap it back.
        let near = if snapping { END_SLACK } else { 0.0 };
        let revealed = shown.filter(|shown| (shown - offset).abs() > near)?;
        if !self.on_steer.is_empty() {
            let on_steer = self.on_steer;
            doc.report_after_layout(move || on_steer.call(()));
        }
        Some((revealed - offset, how))
    }

    /// What of `rect` each of the two pictures of a short jump is in: they show the same thing where
    /// they meet, which drawn twice would be bolder. Where the way is longer than `rect`, what the old
    /// one holds past that is between them.
    fn clips(&self, rect: Rect, shows: JumpFrame) -> (Rect, Rect) {
        let new = rect.translate(self.direction.axes(shows.new, 0.0));
        let old = match (self.direction, shows.new >= 0.0) {
            (Direction::Vertical, true) => Rect {
                max: pos2(rect.max.x, new.min.y),
                ..rect
            },
            (Direction::Vertical, false) => Rect {
                min: pos2(rect.min.x, new.max.y),
                ..rect
            },
            (Direction::Horizontal, true) => Rect {
                max: pos2(new.min.x, rect.max.y),
                ..rect
            },
            (Direction::Horizontal, false) => Rect {
                min: pos2(new.max.x, rect.min.y),
                ..rect
            },
        };
        (old, new.intersect(rect))
    }

    /// What was shown first by the last layout, wherever it has been moved since, after all that it
    /// is in, outermost first, and the item it is in if that is one shown after where rows are
    /// missing.
    fn anchor(
        &self,
        doc: &Document,
        out: &Rects,
        host: NodeId,
    ) -> (Vec<OffsetAnchor>, Option<NodeId>) {
        let (mut anchors, mut past_missing) = (Vec::new(), None);
        let (Some(mut anchor), true, Some(shown)) = (self.child, self.anchored, self.position)
        else {
            return (anchors, past_missing);
        };
        let (mut shift, mut insets) = (0.0, 0.0);
        let end = shown.offset + shown.viewport;
        for _ in 0..ANCHOR_DEPTH {
            anchors.extend(
                self.content_start(out, host, anchor)
                    .map(|start| OffsetAnchor {
                        id: anchor,
                        start: start - shift - insets,
                    }),
            );
            if doc.is_culled(anchor) {
                break;
            }
            let element = doc.arena.get(anchor);
            let Some(by) = element.scroll_anchor_shift() else {
                break;
            };
            let within = shift + self.direction.main(by);
            let mut next = None;
            let mut rows_missing = false;
            element.for_each_scroll_anchor(&mut |child, takes| {
                let Some((start, rect)) = self.content_start(out, host, child).zip(out.get(&child))
                else {
                    return ControlFlow::Continue(());
                };
                let start = start - within;
                if start + self.direction.main(rect.size()) <= shown.offset {
                    return ControlFlow::Continue(());
                }
                if next.is_some() && start >= end {
                    return ControlFlow::Break(());
                }
                match takes {
                    ScrollAnchor::Sticks => {}
                    ScrollAnchor::RowsMissing => rows_missing = true,
                    ScrollAnchor::Holds => {
                        let past = rows_missing || self.past_missing == Some(child);
                        if past {
                            (past_missing, rows_missing) = (Some(child), false);
                        }
                        if past || next.is_none() {
                            next = Some(child);
                        }
                    }
                }
                ControlFlow::Continue(())
            });
            match next {
                Some(next) => {
                    insets += self.direction.main(element.scroll_anchor_inset());
                    (anchor, shift) = (next, within);
                }
                None => break,
            }
        }
        (anchors, past_missing)
    }
}

const ANCHOR_DEPTH: usize = 16;
const END_SLACK: f32 = 1.0;

fn revealed_offset(start: f32, end: f32, offset: f32, length: f32) -> Option<f32> {
    if start <= offset && end >= offset + length {
        return None;
    }
    let revealed = if start < offset {
        start
    } else if end > offset + length {
        (end - length).min(start)
    } else {
        return None;
    };
    Some(revealed.max(0.0))
}

impl Element for OffsetNode {
    fn measure(&self, doc: &mut Document, painter: &Painter, available: Vec2) -> Vec2 {
        let (_, cross) = self.direction.main_and_cross(available);
        let size = self.child.map_or(Vec2::ZERO, |child| {
            crate::layout::measure(
                doc,
                painter,
                child,
                self.direction.axes(f32::INFINITY, cross),
            )
        });
        let (length, content) = self.direction.main_and_cross(size);
        let unbounded = !self.direction.main_and_cross(available).0.is_finite();
        let length = match self.fits || unbounded {
            true => length,
            false => 0.0,
        };
        self.direction.axes(length, content)
    }

    fn least_length(
        &self,
        doc: &mut Document,
        painter: &Painter,
        direction: Direction,
        cross: f32,
    ) -> Option<f32> {
        if direction == self.direction {
            return Some(0.0);
        }
        let child = self.child?;
        Some(crate::layout::least_length(
            doc, painter, child, direction, cross,
        ))
    }

    fn layout(&mut self, doc: &mut Document, painter: &Painter, rect: Rect, out: &Rects) {
        let host = doc.laying_out().expect("an offset is laid out as itself");
        let (main, cross) = self.direction.main_and_cross(rect.size());
        let frame = doc.layout_frame();
        if self.to_end && self.reached_end.is_some_and(|reached| reached != frame) {
            self.to_end = false;
        }
        let snapping = self.snaps_to_end();
        self.keep(doc, out, host, snapping);
        self.anchored = true;
        let content = self.content_length(doc, painter, main, cross);
        if snapping {
            self.offset = self.end(main, content);
        }
        let covered = doc.offset_insets(host).along(self.direction);
        let position = self.settled(main, content, covered);
        let outer = doc.take_anchor_shift();
        let invalidated = doc.invalidated_after_layout();
        let pinned = doc.replace_pinned_to_end(snapping.then_some(self.direction));
        self.place(doc, painter, rect, out, position, host);
        doc.replace_pinned_to_end(pinned);
        let settling = doc.invalidated_after_layout() != invalidated;
        let reported = doc.take_anchor_shift();
        let held = match snapping {
            true => 0.0,
            false => reported + self.drift(doc, out, host),
        };
        let revealed = match self.revealed_moves(doc, host, invalidated) {
            // Where it comes to is known once what it is in was laid out where it went.
            true => {
                doc.invalidate_after_layout(host);
                None
            }
            false => self.revealed(doc, out, host, position, self.offset + held, snapping),
        };
        doc.report_anchor_shift(outer);
        doc.jumps.push(host, held);
        if self.jumps && revealed.is_some_and(|(_, how)| how.shows()) {
            doc.ask_jump(host, self.offset + held);
        }
        let shift = held + revealed.map_or(0.0, |(by, _)| by);
        if shift != 0.0 {
            self.offset += shift;
            self.anchored = false;
            doc.invalidate_after_layout(host);
        }
        if snapping && revealed.is_some() {
            self.to_end = false;
            self.pinned = self.offset >= position.max_offset() - END_SLACK;
        }
        if self.to_end && !settling {
            self.reached_end = Some(frame);
        }
        self.position = Some(position);
        if shift == 0.0 && doc.has_rows_missing() {
            self.past_missing = None;
            self.past_missing = self.anchor(doc, out, host).1;
        }
        // A layout that shifted the offset lays the content out again in this frame: the
        // position is reported from that one, where the offset and the content's places agree.
        // Reported from this one, it would pair the rows the shift has yet to move with the
        // offset before it.
        if !self.on_change.is_empty() && shift == 0.0 && self.reported != Some(position) {
            self.reported = Some(position);
            let on_change = self.on_change;
            doc.report_after_layout(move || on_change.call(position));
        }
    }

    fn paint(&self, doc: &Document, painter: &Painter, rects: &Rects, rect: Rect) {
        let Some(host) = self.host else {
            return;
        };
        let Some(child) = self.child.filter(|child| rects.contains_key(child)) else {
            return;
        };
        let content = |painter: &Painter, by: f32, clip: Rect| {
            let by = self.translation + self.direction.axes(by, 0.0);
            let entered = painter.shifted(SpaceId::inside(host, 1), by, clip);
            crate::paint::paint(doc, &entered, rects, child);
        };
        self.drawn.set(self.translation);
        let offset = (self.position).map_or(self.offset, |position| position.clamped());
        match doc.jumps.of(host, offset) {
            None => content(painter, 0.0, rect),
            Some(jump) => {
                let grid = doc.pixel_grid();
                let shows = JumpFrame {
                    old: grid.snap(jump.frame.old),
                    new: grid.snap(jump.frame.new),
                    ..jump.frame
                };
                let clips = self.clips(rect, shows);
                let (old_clip, new_clip) = if jump.fades { (rect, rect) } else { clips };
                let faded = |slot: u8, opacity: f32| {
                    let space = SpaceId::inside(host, slot);
                    painter.faded(space, Rect::EVERYTHING, [0.0; 4], opacity)
                };
                let old = jump.at + self.direction.axes(shows.old, 0.0);
                faded(2, shows.old_opacity)
                    .with_clip_rect(old_clip)
                    .picture(jump.picture, old);
                content(&faded(3, shows.new_opacity), shows.new, new_clip);
            }
        }
        doc.paint_hung_handles(host, painter);
    }

    fn children(&self) -> Vec<NodeId> {
        self.child.into_iter().collect()
    }

    fn for_each_child(&self, visit: &mut dyn FnMut(NodeId)) {
        if let Some(child) = self.child {
            visit(child);
        }
    }

    fn remove_child(&mut self, child: NodeId) {
        if self.child == Some(child) {
            self.child = None;
        }
    }

    fn kind(&self) -> &'static str {
        "offset"
    }

    fn detail(&self) -> Option<String> {
        (self.direction == Direction::Horizontal).then(|| "horizontal".to_string())
    }

    fn properties(&self) -> Vec<(&'static str, String)> {
        let mut properties = vec![
            ("direction", format!("{:?}", self.direction)),
            ("offset", self.offset.to_string()),
            ("fits", self.fits.to_string()),
        ];
        if self.follows_end {
            properties.push(("follows end", self.pinned.to_string()));
        }
        if let Some(position) = self.position {
            properties.push(("content", position.content.to_string()));
            properties.push(("viewport", position.viewport.to_string()));
        }
        properties
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub fn item_rect(direction: Direction, rect: Rect, start: f32, length: f32) -> Rect {
    match direction {
        Direction::Horizontal => {
            Rect::from_min_size(pos2(start, rect.top()), vec2(length, rect.height()))
        }
        Direction::Vertical => {
            Rect::from_min_size(pos2(rect.left(), start), vec2(rect.width(), length))
        }
    }
}

impl Document {
    pub fn create_offset(&mut self, child: NodeId) -> NodeOf<OffsetNode> {
        self.arena.insert(OffsetNode::new(child))
    }

    pub fn set_offset_direction(&mut self, offset: NodeOf<OffsetNode>, direction: Direction) {
        if self.arena.get_as::<OffsetNode>(offset).direction == direction {
            return;
        }
        let node = self.arena.get_mut_as::<OffsetNode>(offset);
        node.direction = direction;
        node.unanchor();
    }

    pub fn set_offset_fits(&mut self, offset: NodeOf<OffsetNode>, fits: bool) {
        if self.arena.get_as::<OffsetNode>(offset).fits != fits {
            self.arena.get_mut_as::<OffsetNode>(offset).fits = fits;
        }
    }

    pub fn set_offset_insets(&mut self, offset: NodeOf<OffsetNode>, insets: Sides) {
        self.cover_offset(offset.id(), insets);
    }

    pub fn offset_value(&self, offset: NodeOf<OffsetNode>) -> f32 {
        self.arena.get_as::<OffsetNode>(offset).offset
    }

    pub fn offset_position(&self, offset: NodeOf<OffsetNode>) -> Option<ScrollPosition> {
        self.arena.get_as::<OffsetNode>(offset).position
    }

    pub fn set_offset_value(&mut self, offset: NodeOf<OffsetNode>, value: f32) {
        let node = self.arena.get_as::<OffsetNode>(offset);
        let on_steer = node.on_steer;
        if node.offset != value || node.anchored {
            let node = self.arena.relayout_alone_mut_as::<OffsetNode>(offset);
            node.moved_to(value);
            node.unanchor();
        }
        if on_steer.is_empty() {
            return;
        }
        match self.laying_out() {
            Some(_) => self.report_after_layout(move || on_steer.call(())),
            None => crate::current::enter(self, || on_steer.call(())),
        }
    }

    /// Whether `offset` shows how it went to a place someone asked to see. One that moves what its
    /// content lies on too, as a sheet does, is there at once.
    pub fn set_offset_jumps(&mut self, offset: NodeOf<OffsetNode>, jumps: bool) {
        self.arena.state_mut_as::<OffsetNode>(offset).jumps = jumps;
    }

    /// Moves it to `value` without telling `on_steer`, as `how` says.
    pub fn drive_offset(&mut self, offset: NodeOf<OffsetNode>, value: f32, how: OffsetMove) {
        let node = self.arena.get_as::<OffsetNode>(offset);
        let from = node.offset;
        if from == value {
            return;
        }
        if how.shows() && node.jumps {
            self.ask_jump(offset.id(), from);
        }
        let node = self.arena.relayout_alone_mut_as::<OffsetNode>(offset);
        node.moved_to(value);
        if !how.holds() {
            node.unanchor();
        }
    }

    pub fn set_offset_follows_end(&mut self, offset: NodeOf<OffsetNode>, follows: bool) {
        if self.arena.get_as::<OffsetNode>(offset).follows_end != follows {
            self.arena
                .relayout_alone_mut_as::<OffsetNode>(offset)
                .follows_end = follows;
        }
    }

    /// Moves it to its end, however long its content turns out to be, as `how` says.
    pub fn offset_to_end(&mut self, offset: NodeOf<OffsetNode>, how: OffsetMove) {
        let node = self.arena.get_as::<OffsetNode>(offset);
        if node.jumps && how.shows() {
            self.ask_jump(offset.id(), node.offset);
        }
        let node = self.arena.relayout_alone_mut_as::<OffsetNode>(offset);
        node.pinned = true;
        node.to_end = true;
        node.reached_end = None;
        node.unanchor();
    }

    pub fn set_offset_on_steer(
        &mut self,
        offset: NodeOf<OffsetNode>,
        handler: impl FnMut(()) + 'static,
    ) {
        self.arena.state_mut_as::<OffsetNode>(offset).on_steer = Callback::new(handler);
    }

    pub fn first_offset_within(&self, id: NodeId) -> Option<NodeOf<OffsetNode>> {
        if !self.contains(id) {
            return None;
        }
        if let Some(offset) = self.arena.kind_of::<OffsetNode>(id) {
            return Some(offset);
        }
        self.arena
            .get(id)
            .children()
            .into_iter()
            .find_map(|child| self.first_offset_within(child))
    }

    pub fn scroll_offset(&self, scroll: NodeId) -> f32 {
        self.first_offset_within(scroll)
            .map_or(0.0, |offset| self.offset_value(offset))
    }

    pub fn set_scroll_offset(&mut self, scroll: NodeId, offset: f32) {
        if let Some(node) = self.first_offset_within(scroll) {
            self.set_offset_value(node, offset);
        }
    }

    pub fn set_offset_on_change(
        &mut self,
        offset: NodeOf<OffsetNode>,
        handler: impl FnMut(ScrollPosition) + 'static,
    ) {
        self.arena.state_mut_as::<OffsetNode>(offset).on_change = Callback::new(handler);
    }
}

impl Document {
    /// Where someone goes in it in the same update wins over what is only kept in view.
    fn reveal_in(&mut self, host: NodeId, reveal: Reveal) {
        let asked = self.reveals.get(&host);
        if asked.is_some_and(|asked| asked.how.shows() && !reveal.how.shows()) {
            return;
        }
        let target = reveal.target;
        self.reveals.insert(host, reveal);
        if !self.arena.taken(host) {
            self.arena.invalidate_node(host);
        }
        // A list lays out a row it had set aside, which it then finds is to be revealed.
        if self.node_rect(target).is_none() {
            self.arena.invalidate_node(target);
        }
    }

    pub(crate) fn take_reveal(&mut self, offset: NodeId) -> Option<Reveal> {
        self.reveals.remove(&offset)
    }

    /// Whether `node` is somewhere in `around`, and not it itself.
    fn is_in(&self, node: NodeId, around: NodeId) -> bool {
        let mut above = self.arena.parent(node);
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            match above {
                Some(at) if at == around => return true,
                Some(at) => above = self.arena.parent(at),
                None => return false,
            }
        }
        false
    }

    fn enclosing_viewers(&self, node: NodeId) -> Vec<NodeId> {
        let mut viewers = Vec::new();
        let mut current = self.arena.parent(node);
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            let Some(id) = current else {
                break;
            };
            if self.arena.made_as::<OffsetNode>(id).is_some()
                || self.arena.made_as::<CanvasNode>(id).is_some()
            {
                viewers.push(id);
            }
            // An overlay is placed by its anchor, not by the scrolls around where it is
            // declared: revealing what it holds scrolls none of them (a sheet opening with a
            // focused field leaves the page under it where it is).
            if self
                .arena
                .made_as::<crate::base::overlay::OverlayNode>(id)
                .is_some()
            {
                break;
            }
            current = self.arena.parent(id);
        }
        viewers
    }

    pub fn is_cut(&self, node: NodeId) -> bool {
        let Some(rect) = self.node_rect(node) else {
            return false;
        };
        self.enclosing_viewers(node).into_iter().any(|viewer| {
            self.node_rect(viewer)
                .is_some_and(|shown| !shown.expand(0.5).contains_rect(rect))
        })
    }

    /// The position of the nearest vertical `Offset` around `node` (not `node` itself),
    /// stopping at an overlay as `reveal` does: how much of what a scroll holds shows at
    /// once, a page of it.
    pub fn enclosing_scroll(&self, node: NodeId) -> Option<ScrollPosition> {
        self.enclosing_viewers(node).into_iter().find_map(|viewer| {
            let offset = self.arena.made_as::<OffsetNode>(viewer)?;
            let vertical = self.arena.get_as::<OffsetNode>(offset).direction == Direction::Vertical;
            vertical.then(|| self.offset_position(offset)).flatten()
        })
    }

    /// The `Offset`s around `node` (not `node` itself), innermost first, up to the overlay it is in.
    pub fn offsets_around(&self, node: NodeId) -> Vec<NodeId> {
        let mut viewers = self.enclosing_viewers(node);
        viewers.retain(|viewer| self.arena.made_as::<OffsetNode>(*viewer).is_some());
        viewers
    }

    /// What of the window the `Offset`s around `node` leave clear, if any is covered
    /// (`set_offset_insets`). They are placed before what they hold is laid out.
    pub(crate) fn clear_around(&self, node: NodeId) -> Option<Rect> {
        if !self.covers_offsets() {
            return None;
        }
        let viewers = self.enclosing_viewers(node).into_iter();
        viewers
            .filter_map(|viewer| {
                let insets = self.offset_insets(viewer);
                let covered = insets != Sides::ZERO;
                Some(insets.inside(self.node_rect(viewer).filter(|_| covered)?))
            })
            .reduce(|clear, shown| clear.intersect(shown))
    }

    /// Leaves a request on each enclosing `Offset`, which resolves it inside its own layout.
    /// A `Canvas` cannot move its own view, so it answers through its `on_reveal` callback
    /// with the pan to make.
    ///
    /// Of `part` of `node`, in fractions of its size (a list's slot), an `Offset` brings that into
    /// view; a `Canvas` the whole node. `how` says whether someone goes there or it is kept in view.
    pub fn reveal(&mut self, node: NodeId, part: Option<Rect>, how: OffsetMove) {
        for viewer in self.enclosing_viewers(node) {
            self.reveal_in(
                viewer,
                Reveal {
                    target: node,
                    part,
                    how,
                },
            );
        }
    }

    pub(crate) fn reveal_in_canvases(&mut self, node: NodeId) {
        for viewer in self.enclosing_viewers(node) {
            if self.arena.made_as::<CanvasNode>(viewer).is_some() {
                let (part, how) = (None, OffsetMove::Jumps);
                self.reveal_in(
                    viewer,
                    Reveal {
                        target: node,
                        part,
                        how,
                    },
                );
            }
        }
    }

    /// Brings what has the focus into view, as it went there or to keep it there, which `how` says.
    pub(crate) fn reveal_focus(&mut self, how: OffsetMove) {
        let Some(focused) = self.input.focused else {
            return;
        };
        for viewer in self.enclosing_viewers(focused) {
            // What the focused node asked to show of what is in it, as it moved within that, is
            // what the person went to.
            let asked = self.reveals.get(&viewer).map(|reveal| reveal.target);
            let within = asked.is_some_and(|asked| self.is_in(asked, focused));
            if !within {
                self.reveal_in(
                    viewer,
                    Reveal {
                        target: focused,
                        part: None,
                        how,
                    },
                );
            }
        }
    }
}
