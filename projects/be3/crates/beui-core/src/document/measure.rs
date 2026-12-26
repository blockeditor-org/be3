//! Telling what asked where nodes are laid out. Layout notes what it places anew and the spaces
//! it moves (`Document::tell_placed`, `tell_carried`), and only what they hold is told.

use be_lib_stable_hash::HashSet;
use beui_reactive::{OwnedSignal, OwnedTrigger, ReadSignal, Set, Trigger};
use beui_types::{NodeId, Pos2, Rect, Vec2};

use super::Document;
use crate::base::text::{LaidText, TextNode};
use crate::node::{NodeMap, Placed, SpaceId};

#[derive(Default)]
pub(super) struct Measures {
    rects: NodeMap<OwnedSignal<Option<Rect>>>,
    texts: NodeMap<OwnedSignal<Option<LaidText>>>,
    /// Woken when a node, or what is inside one, moves in the space it is in.
    follows: NodeMap<OwnedTrigger>,
    /// The children of the frames that move them, each with its frame and where that holds it before
    /// moving it.
    held: NodeMap<(NodeId, Pos2)>,
    /// The nodes above and every one above those: a node placed anew is looked through only
    /// where one of them is.
    asked: HashSet<NodeId>,
    /// What layout placed anew, or no longer places, since what asked was told.
    placed: Vec<NodeId>,
    /// The nodes whose space inside them moved since then.
    carried: Vec<NodeId>,
}

impl Measures {
    pub(super) fn forget(&mut self, id: NodeId) {
        self.rects.remove(&id);
        self.texts.remove(&id);
        self.follows.remove(&id);
        self.held.remove(&id);
        self.asked.remove(&id);
    }

    pub(super) fn pending(&self) -> bool {
        !self.placed.is_empty() || !self.carried.is_empty()
    }
}

impl Document {
    pub fn watch_measure(&mut self, id: NodeId) -> ReadSignal<Option<Rect>> {
        if let Some(watched) = self.measures.rects.get(&id) {
            return watched.read_only();
        }
        // The first ask is answered at once, as the HTML core answers it: only what changes
        // after comes a frame late under `delay_measurement`.
        let watched = OwnedSignal::new(self.own_rect(id));
        let read = watched.read_only();
        self.measures.rects.insert(id, watched);
        self.asked_of(id);
        read
    }

    pub fn watch_measure_text(&mut self, id: NodeId) -> ReadSignal<Option<LaidText>> {
        if let Some(watched) = self.measures.texts.get(&id) {
            return watched.read_only();
        }
        let watched = OwnedSignal::new(self.laid_text(id));
        let read = watched.read_only();
        self.measures.texts.insert(id, watched);
        self.asked_of(id);
        read
    }

    /// What wakes as `id` moves in its window: one trigger for it, and one for each node above
    /// it that moves what it holds.
    pub fn follow(&mut self, id: NodeId) -> Vec<Trigger> {
        let mut hosts = vec![id];
        let mut child = id;
        let mut space = self.rects.placed(&id).and_then(|placed| placed.space);
        while let Some(within) = space {
            if within.slot() > 0 || self.held_by(child, within).is_some() {
                hosts.push(within.node());
            }
            child = within.node();
            space = self.rects.space_above(within);
        }
        hosts
            .into_iter()
            .map(|host| {
                if let Some(follow) = self.measures.follows.get(&host) {
                    return follow.handle();
                }
                let follow = OwnedTrigger::new();
                let handle = follow.handle();
                self.measures.follows.insert(host, follow);
                self.asked_of(host);
                handle
            })
            .collect()
    }

    fn asked_of(&mut self, id: NodeId) {
        self.note_asked(id);
        // Asked as a layout runs, it is told once that is done.
        if self.layout_parent.is_some() {
            self.measures.placed.push(id);
        }
    }

    fn note_asked(&mut self, id: NodeId) {
        let mut current = Some(id);
        while let Some(node) = current
            && self.measures.asked.insert(node)
        {
            current = self.arena.parent(node);
        }
    }

    /// The frame being laid out, which moves its child `id`, holds it at `at` before that.
    pub(crate) fn hold_child(&mut self, id: NodeId, at: Pos2) {
        let Some(frame) = self.layout_parent else {
            return;
        };
        if self.measures.held.insert(id, (frame, at)) != Some((frame, at)) {
            self.tell_anew(id);
        }
    }

    /// Where a frame that moves `id` holds it, `id` being placed in that frame's space `within`.
    fn held_by(&self, id: NodeId, within: SpaceId) -> Option<Pos2> {
        let (frame, at) = self.measures.held.get(&id)?;
        (within == SpaceId::of(*frame)).then_some(*at)
    }

    /// Layout placed `id` at `placed`, where it was at `previous`.
    pub(super) fn tell_placed(&mut self, id: NodeId, previous: Option<Placed>, placed: Placed) {
        if !self.measures.asked.contains(&id) {
            return;
        }
        // It may have come to another parent, or have been asked of before it had one.
        if let Some(parent) = self.layout_parent.or_else(|| self.arena.parent(id)) {
            self.note_asked(parent);
        }
        let mut moved = previous != Some(placed);
        if moved
            && let Some(frame) = placed.space
            && self.held_by(id, frame).is_some()
        {
            self.tell_carried(frame.node());
            moved = previous.is_none_or(|previous| {
                previous.space != placed.space || previous.rect.size() != placed.rect.size()
            });
        }
        if moved || self.measures.texts.contains_key(&id) {
            self.measures.placed.push(id);
        }
    }

    pub(super) fn tell_anew(&mut self, id: NodeId) {
        if self.measures.asked.contains(&id) {
            self.measures.placed.push(id);
        }
    }

    pub(super) fn tell_carried(&mut self, host: NodeId) {
        if self.measures.follows.contains_key(&host) {
            self.measures.carried.push(host);
        }
    }

    /// Where `id` is in the nearest space around it that moves what it holds.
    fn own_rect(&self, id: NodeId) -> Option<Rect> {
        let mut placed = self.rects.placed(&id)?;
        let size = placed.rect.size();
        let mut at = Vec2::ZERO;
        let mut child = id;
        loop {
            let within = placed.space.filter(|space| space.slot() == 0);
            let held = within.and_then(|space| self.held_by(child, space));
            at += held.unwrap_or(placed.rect.min).to_vec2();
            let above = within.filter(|_| held.is_none()).map(|space| space.node());
            let Some((above, at_above)) =
                above.and_then(|above| Some((above, self.rects.placed(&above)?)))
            else {
                break;
            };
            (child, placed) = (above, at_above);
        }
        Some(Rect::from_min_size(Pos2::ZERO + at, size))
    }

    fn laid_text(&self, id: NodeId) -> Option<LaidText> {
        let text = self.arena.kind_of::<TextNode>(id)?;
        self.rects.placed(&id)?;
        self.arena.get_as::<TextNode>(text).laid_text(text)
    }

    /// Tells what asked of a node that moved, or of one inside it, down to the spaces that move
    /// what they hold: where a node is in one of those does not change with it.
    pub(super) fn publish_measurements(&mut self) {
        if !self.measures.pending() {
            return;
        }
        let mut moved = std::mem::take(&mut self.measures.placed);
        let mut woken: Vec<Trigger> = std::mem::take(&mut self.measures.carried)
            .iter()
            .filter_map(|host| self.measures.follows.get(host))
            .map(OwnedTrigger::handle)
            .collect();
        let (mut rects, mut texts) = (Vec::new(), Vec::new());
        let mut seen = HashSet::default();
        while let Some(id) = moved.pop() {
            if !self.measures.asked.contains(&id) || !seen.insert(id) {
                continue;
            }
            if let Some(watched) = self.measures.rects.get(&id) {
                rects.push((watched.handle(), self.own_rect(id)));
            }
            if let Some(watched) = self.measures.texts.get(&id) {
                texts.push((watched.handle(), self.laid_text(id)));
            }
            woken.extend(self.measures.follows.get(&id).map(OwnedTrigger::handle));
            let within = SpaceId::of(id);
            let inside = |child: &NodeId| {
                self.rects
                    .placed(child)
                    .is_some_and(|placed| placed.space == Some(within))
                    && self.held_by(*child, within).is_none()
            };
            moved.extend(self.placements.children(id).iter().copied().filter(inside));
        }
        self.work.note_told(seen.len());
        if rects.is_empty() && texts.is_empty() && woken.is_empty() {
            return;
        }
        crate::current::enter(self, || {
            for (write, rect) in rects {
                write.set(rect);
            }
            for (write, laid) in texts {
                write.set(laid);
            }
            for trigger in woken {
                trigger.notify();
            }
        });
    }
}
