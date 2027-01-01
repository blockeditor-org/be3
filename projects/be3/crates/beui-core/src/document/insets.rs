//! The insets the document's frames take (`beui_types::insets`), worked out between its layouts:
//! an inset taken anew lays the frame that takes it out again.

use be_lib_stable_hash::HashMap;
use beui_tree::callback::Callback;
use beui_types::insets::{InsetTree, Offers};
use beui_types::{InsetSides, Sides, WindowId};

use super::*;
use crate::base::frame::FrameNode;

/// Hears what a frame takes.
type Heard = Callback<Sides>;

#[derive(Default)]
pub(super) struct Insets {
    /// The frames that take insets, and what hears how much each does.
    takers: Vec<(NodeOf<FrameNode>, Heard)>,
    /// The layout revision they were last worked out at.
    worked_out: Option<u64>,
    /// What the document's root is offered: what its window keeps clear beside it.
    offered: Sides,
    /// How far in from its edges each covered `Offset` is clear: what it reveals and a sticky
    /// child stop there.
    offsets: HashMap<NodeId, Sides>,
    /// Which nodes show something where they are placed (`Element::shows`), of those asked about
    /// in this working out.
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
            false => Sides::ZERO,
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

    /// What `window` keeps clear beside what is laid out in it, which that is offered.
    pub(crate) fn insets_of(&self, window: WindowId) -> Sides {
        match window.is_main() {
            true => self.insets.offered,
            false => self
                .context()
                .map_or(Sides::ZERO, |ctx| ctx.windows().covered(window)),
        }
    }

    /// `rect`, what the document lays out in `window`, and what the window keeps clear beside it.
    pub(crate) fn with_insets(&self, window: WindowId, rect: Rect) -> Rect {
        self.insets_of(window).around(rect)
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

    fn work_out_insets(&mut self) -> bool {
        if self.insets.takers.is_empty()
            || self.insets.worked_out == Some(self.arena.layout_revision)
        {
            return false;
        }
        let mut takers = std::mem::take(&mut self.insets.takers);
        takers.retain(|(frame, _)| self.arena.contains(*frame));
        let arena = &self.arena;
        let offsets = &mut self.insets.offsets;
        offsets.retain(|offset, _| arena.contains(*offset));
        self.insets.shown.get_mut().clear();
        let mut offers = Offers::new(&*self);
        let mut moved = Vec::new();
        for (frame, heard) in &takers {
            let node = self.arena.get_as::<FrameNode>(*frame);
            let taken = node.takes_insets.of(offers.offered(frame.id()));
            if node.insets_taken != taken {
                moved.push((*frame, taken, *heard));
            }
        }
        self.insets.takers = takers;
        for (frame, taken, _) in &moved {
            self.arena.get_mut_as::<FrameNode>(*frame).insets_taken = *taken;
        }
        self.insets.worked_out = Some(self.arena.layout_revision);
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
