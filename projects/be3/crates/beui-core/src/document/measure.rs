//! Telling what asked where nodes are laid out. Layout notes what it places anew and the spaces
//! it moves (`Document::tell_placed`, `tell_carried`), and only what they hold is told.

use be_lib_stable_hash::HashSet;
use beui_reactive::{OwnedSignal, OwnedTrigger, ReadSignal, Set, Trigger};
use beui_types::{NodeId, Rect, Vec2};

use super::Document;
use crate::base::frame::FrameNode;
use crate::base::text::{LaidText, TextNode};
use crate::node::{NodeMap, Placed, SpaceId};

#[derive(Default)]
pub(super) struct Measures {
    rects: NodeMap<OwnedSignal<Option<Rect>>>,
    texts: NodeMap<OwnedSignal<Option<LaidText>>>,
    /// Woken when a node, or what is inside one, moves in the space it is in.
    follows: NodeMap<OwnedTrigger>,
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
        let mut space = self.rects.placed(&id).and_then(|placed| placed.space);
        while let Some(held) = space {
            if held.slot() > 0 {
                hosts.push(held.node());
            }
            space = self.rects.space_above(held);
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

    /// Layout placed `id` in its parent, `moved` if not as before.
    pub(super) fn tell_placed(&mut self, id: NodeId, moved: bool) {
        if !self.measures.asked.contains(&id) {
            return;
        }
        // It may have come to another parent, or have been asked of before it had one.
        if let Some(parent) = self.layout_parent.or_else(|| self.arena.parent(id)) {
            self.note_asked(parent);
        }
        if moved || self.measures.texts.contains_key(&id) {
            self.measures.placed.push(id);
        }
    }

    pub(super) fn tell_unplaced(&mut self, id: NodeId) {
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
        loop {
            let within = placed.space.filter(|space| space.slot() == 0);
            let held = within.and_then(|space| self.held_by_frame(space.node()));
            at += held.unwrap_or(placed.rect.min.to_vec2());
            match within
                .filter(|_| held.is_none())
                .and_then(|space| self.rects.placed(&space.node()))
            {
                Some(above) => placed = above,
                None => break,
            }
        }
        Some(Rect::from_min_size(beui_types::Pos2::ZERO + at, size))
    }

    /// Where a frame that moves its child holds it before moving it.
    fn held_by_frame(&self, id: NodeId) -> Option<Vec2> {
        let frame = self.arena.kind_of::<FrameNode>(id)?;
        self.arena.get_as::<FrameNode>(frame).holds_at()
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
            let inside = |child: &NodeId| {
                self.rects
                    .placed(child)
                    .is_some_and(|placed: Placed| placed.space == Some(SpaceId::of(id)))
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
