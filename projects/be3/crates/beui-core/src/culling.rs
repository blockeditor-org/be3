//! What layout never culls, however far scrolled out of sight: a node an open overlay lies
//! within, since an overlay shows wherever what holds it was scrolled, one that what a scroll is
//! asked to reveal lies within, since it goes where that is laid out, and a node on the focused node's
//! line, which keeps its focus. That line stops at a scroll within the focused node: a
//! scroll that holds the focus still lays out only what of its content is near the view. Each
//! line is walked once a layout pass and kept.

use beui_types::NodeId;

use crate::base::offset::OffsetNode;
use crate::node::{ANCESTOR_LIMIT, Arena, NodeMap};

#[derive(Default)]
pub(crate) struct Culling {
    kept: KeptLine,
    focus: FocusLine,
}

/// The nodes an open overlay or what is to be revealed lies within, as of a layout pass.
#[derive(Default)]
struct KeptLine {
    pass: Option<u64>,
    ancestors: NodeMap<u64>,
}

/// The focused node's ancestors, and which nodes lie within it with no scroll between, as of a
/// layout pass.
#[derive(Default)]
struct FocusLine {
    key: Option<(u64, NodeId)>,
    epoch: u64,
    ancestors: NodeMap<u64>,
    within: NodeMap<(u64, bool)>,
}

impl Culling {
    /// Whether the lines of `walk_kept` were walked in layout pass `pass`.
    pub(crate) fn walked_kept(&self, pass: u64) -> bool {
        self.kept.pass == Some(pass)
    }

    /// Walks the line of each of `kept`, the open overlays and what is to be revealed, up to the
    /// root, for layout pass `pass`.
    pub(crate) fn walk_kept(&mut self, arena: &Arena, pass: u64, kept: Vec<NodeId>) {
        let line = &mut self.kept;
        line.pass = Some(pass);
        line.ancestors.clear();
        for node in kept {
            let mut current = Some(node);
            for _ in 0..ANCESTOR_LIMIT {
                let Some(node) = current else { break };
                if line.ancestors.insert(node, pass) == Some(pass) {
                    break;
                }
                current = arena.parent(node);
            }
        }
    }

    /// Whether one of those lies within `id`, as of the walk in layout pass `pass`.
    pub(crate) fn holds_kept(&self, pass: u64, id: NodeId) -> bool {
        self.kept.ancestors.get(&id) == Some(&pass)
    }

    /// Whether `id` lies on `focused`'s line in layout pass `pass`: an ancestor of it, or
    /// within it with no scroll between.
    pub(crate) fn holds_focus(
        &mut self,
        arena: &Arena,
        pass: u64,
        focused: NodeId,
        id: NodeId,
    ) -> bool {
        let key = (pass, focused);
        let line = &mut self.focus;
        if line.key != Some(key) {
            line.key = Some(key);
            line.epoch += 1;
            let mut current = Some(focused);
            for _ in 0..ANCESTOR_LIMIT {
                let Some(node) = current else { break };
                line.ancestors.insert(node, line.epoch);
                current = arena.parent(node);
            }
        }
        let epoch = line.epoch;
        if line.ancestors.get(&id) == Some(&epoch) {
            return true;
        }
        let mut walked = Vec::new();
        let mut current = Some(id);
        let mut within = false;
        for _ in 0..ANCESTOR_LIMIT {
            let Some(node) = current else { break };
            if !walked.is_empty() && arena.made_as::<OffsetNode>(node).is_some() {
                break;
            }
            if let Some(&(stamp, known)) = line.within.get(&node)
                && stamp == epoch
            {
                within = known;
                break;
            }
            if node == focused {
                within = true;
                break;
            }
            walked.push(node);
            current = arena.parent(node);
        }
        for node in walked {
            line.within.insert(node, (epoch, within));
        }
        within
    }
}
