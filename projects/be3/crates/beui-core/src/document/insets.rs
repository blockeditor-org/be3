//! The insets the document's frames take (`beui_types::insets`), worked out between its layouts:
//! an inset taken anew lays the frame that takes it out again.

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
    /// The layout revision they were last worked out at.
    worked_out: Option<u64>,
}

impl InsetTree for Document {
    type Node = NodeId;

    fn parent(&self, node: &NodeId) -> Option<NodeId> {
        self.arena.parent(*node)
    }

    fn pass(&self, parent: &NodeId, offered: Sides, offer: &mut dyn FnMut(NodeId, Sides)) {
        if let Some(element) = self.arena.try_get(*parent) {
            element.pass_insets(self, offered, offer);
        }
    }
}

impl Document {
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

    /// Works out again what the frames that take insets take, though nothing's layout changed: a
    /// frame became a surface, or is one no more.
    pub(crate) fn forget_insets(&mut self) {
        self.insets.worked_out = None;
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
