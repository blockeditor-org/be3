//! The insets the document's frames take (`beui_types::insets`), worked out between its layouts:
//! an inset taken anew lays the frame that takes it out again.

use be_lib_stable_hash::HashMap;
use beui_tree::callback::Callback;
use beui_types::insets::{InsetTree, Offers};
use beui_types::{InsetSides, Sides};

use super::*;
use crate::base::frame::FrameNode;

/// Hears what a frame takes.
type Heard = Callback<Sides>;

#[derive(Default)]
pub(super) struct Insets {
    /// The frames that take insets, and what hears how much each does.
    takers: Vec<(NodeOf<FrameNode>, Heard)>,
    /// Which nodes were marked for layout when they were last worked out (`Arena::relaid_len`),
    /// and how often one had moved (`Arena::moves`): what `offers` and `shown` hold is as of then.
    worked_out: Option<(u64, u64)>,
    offers: Offers<NodeId>,
    /// One of `offers` hung in no tree, and may be put in one unheard of.
    loose: Cell<bool>,
    /// What the document's root is offered: what its window keeps clear beside it.
    offered: Sides,
    /// How far in from its edges each covered `Offset` is clear: what it reveals and a sticky
    /// child stop there.
    offsets: HashMap<NodeId, Sides>,
    /// Which nodes show something where they are placed (`Element::shows`), of those asked about.
    shown: RefCell<HashMap<NodeId, bool>>,
}

impl InsetTree for Document {
    type Node = NodeId;

    fn parent(&self, node: &NodeId) -> Option<NodeId> {
        self.arena.parent(*node)
    }

    fn at_root(&self, node: &NodeId) -> Sides {
        match self.root == Some(*node) {
            true => self.insets.offered,
            false => {
                self.insets.loose.set(true);
                Sides::ZERO
            }
        }
    }

    fn pass(&self, parent: &NodeId, offered: Sides, offer: &mut dyn FnMut(NodeId, Sides)) {
        if let Some(element) = self.arena.try_get(*parent) {
            element.pass_insets(self, offered, offer);
        }
    }
}

impl Document {
    /// Offers the root `insets`, which its window keeps clear beside it.
    pub(super) fn offer_insets(&mut self, insets: Sides) {
        if std::mem::replace(&mut self.insets.offered, insets) != insets {
            self.insets.worked_out = None;
            self.relay_for_viewport();
        }
    }

    /// `rect`, what the document lays its root out in, and what its window keeps clear beside it.
    pub(crate) fn with_insets(&self, rect: Rect) -> Rect {
        self.insets.offered.around(rect)
    }

    pub(crate) fn cover_offset(&mut self, offset: NodeId, insets: Sides) {
        match insets == Sides::ZERO {
            true => self.insets.offsets.remove(&offset),
            false => self.insets.offsets.insert(offset, insets),
        };
    }

    pub(crate) fn offset_insets(&self, offset: NodeId) -> Sides {
        let covered = self.insets.offsets.get(&offset);
        covered.copied().unwrap_or_default()
    }

    pub(crate) fn covers_offsets(&self) -> bool {
        !self.insets.offsets.is_empty()
    }

    /// Whether any of `nodes` shows something where it is placed (`Element::shows`).
    pub(crate) fn any_shows(&self, nodes: impl IntoIterator<Item = NodeId>) -> bool {
        nodes.into_iter().any(|node| {
            let known = self.insets.shown.borrow().get(&node).copied();
            known.unwrap_or_else(|| {
                let element = self.arena.try_get(node);
                let shows = element.is_some_and(|element| element.shows(self));
                self.insets.shown.borrow_mut().insert(node, shows);
                shows
            })
        })
    }

    pub fn set_frame_takes_insets(
        &mut self,
        frame: NodeOf<FrameNode>,
        takes: InsetSides,
        taken: Heard,
    ) {
        if self.arena.get_as::<FrameNode>(frame).takes_insets == takes {
            return;
        }
        self.arena.get_mut_as::<FrameNode>(frame).takes_insets = takes;
        // One that takes none any more is worked out to, and so hears of it.
        if !self.insets.takers.iter().any(|(held, _)| *held == frame) {
            self.insets.takers.push((frame, taken));
        }
    }

    /// Works out what each frame takes until nothing hearing of it changes any.
    pub(super) fn settle_insets(&mut self) {
        for _ in 0..LAYOUTS_PER_FRAME {
            if !self.work_out_insets() {
                return;
            }
        }
    }

    /// Brings `offers` and `shown` up to what was marked for layout since they were worked out, and
    /// says whether anything was. A scroll marks what it moves and the rows that come into view, and
    /// no more of the tree is gone over.
    fn follow_offers(&mut self) -> bool {
        let moves = self.arena.moves();
        let marked = self.insets.worked_out.and_then(|(relaid, then)| {
            let marked = self.arena.relaid_since(relaid)?;
            (then == moves && !self.insets.loose.get()).then_some(marked)
        });
        if marked.is_some_and(<[NodeId]>::is_empty) {
            return false;
        }
        let mut offers = std::mem::take(&mut self.insets.offers);
        let mut marked = marked.map(<[NodeId]>::to_vec);
        if let Some(marked) = &mut marked {
            marked.sort_unstable_by_key(|id| (id.index(), id.generation()));
            marked.dedup();
        }
        match marked.filter(|marked| marked.iter().all(|node| self.shows_as_held(*node))) {
            Some(marked) => {
                for node in marked {
                    match self.arena.contains(node) {
                        true => offers.pass_again(&*self, node),
                        false => offers.let_go(&node),
                    }
                }
            }
            None => {
                self.insets.shown.get_mut().clear();
                self.insets.loose.set(false);
                offers.forget();
            }
        }
        self.insets.offers = offers;
        true
    }

    /// Whether `shown` still holds of `node`; it is let go of there when `node` is gone.
    fn shows_as_held(&self, node: NodeId) -> bool {
        let held = self.insets.shown.borrow().get(&node).copied();
        match (held, self.arena.try_get(node)) {
            (Some(held), Some(element)) => element.shows(self) == held,
            (Some(_), None) => {
                self.insets.shown.borrow_mut().remove(&node);
                true
            }
            (None, _) => true,
        }
    }

    fn work_out_insets(&mut self) -> bool {
        if self.insets.takers.is_empty() || !self.follow_offers() {
            return false;
        }
        let mut takers = std::mem::take(&mut self.insets.takers);
        takers.retain(|(frame, _)| self.arena.contains(*frame));
        let arena = &self.arena;
        let offsets = &mut self.insets.offsets;
        offsets.retain(|offset, _| arena.contains(*offset));
        let mut offers = std::mem::take(&mut self.insets.offers);
        let mut moved = Vec::new();
        for (frame, heard) in &takers {
            let node = self.arena.get_as::<FrameNode>(*frame);
            let taken = node.takes_insets.of(offers.offered(&*self, frame.id()));
            if node.insets_taken != taken {
                moved.push((*frame, taken, *heard));
            }
        }
        self.insets.takers = takers;
        self.insets.offers = offers;
        for (frame, taken, _) in &moved {
            self.arena.get_mut_as::<FrameNode>(*frame).insets_taken = *taken;
        }
        self.insets.worked_out = Some((self.arena.relaid_len(), self.arena.moves()));
        if moved.is_empty() {
            return false;
        }
        crate::current::enter(self, || {
            for (_, taken, heard) in moved {
                heard.call(taken);
            }
        });
        true
    }
}
