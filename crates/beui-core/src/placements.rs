//! What each node was placed with in the last layout that reached it, and which children it
//! placed, so a layout can reuse a placement that still holds and let go of children a parent
//! no longer places. The document decides what a placement means for the arena, the rects and
//! accessibility; this only holds them.

use be_lib_stable_hash::HashSet;
use beui_types::NodeId;

use crate::node::NodeMap;
use crate::painter::PainterState;
use crate::sight::Sight;

#[derive(Default)]
pub(crate) struct Placements {
    held: NodeMap<Placing>,
    children: NodeMap<Vec<NodeId>>,
    /// The parent that placed each node last: a node a portal placed under another parent
    /// since (in another of the document's windows) is that one's, and its old parent's layout
    /// no longer drops it (`dropped_children`).
    parents: NodeMap<NodeId>,
    /// The nodes placed so far in this layout, in order: a node's children are those placed
    /// after its base (`base`).
    placing: Vec<NodeId>,
}

/// What a node was placed with: the painter it was given and its own, what of it shows, and
/// whether it was culled.
#[derive(Clone, Copy)]
pub(crate) struct Placing {
    pub(crate) given: PainterState,
    pub(crate) own: PainterState,
    pub(crate) sight: Sight,
    pub(crate) culled: bool,
}

impl Placements {
    pub(crate) fn get(&self, id: NodeId) -> Option<&Placing> {
        self.held.get(&id)
    }

    pub(crate) fn get_mut(&mut self, id: NodeId) -> Option<&mut Placing> {
        self.held.get_mut(&id)
    }

    /// Keeps what `id` was placed with, answering what it was placed with before.
    pub(crate) fn insert(&mut self, id: NodeId, placing: Placing) -> Option<Placing> {
        self.held.insert(id, placing)
    }

    /// Whether `id` placed its children in a layout that reached it.
    pub(crate) fn placed_children(&self, id: NodeId) -> bool {
        self.children.contains_key(&id)
    }

    /// Forgets which children `id` placed.
    pub(crate) fn forget_children(&mut self, id: NodeId) {
        self.children.remove(&id);
    }

    /// Forgets `id`'s placement, answering the children it placed.
    pub(crate) fn drop(&mut self, id: NodeId) -> Vec<NodeId> {
        self.held.remove(&id);
        self.parents.remove(&id);
        self.children.remove(&id).unwrap_or_default()
    }

    /// Sets the children `id` placed, answering those it placed before.
    pub(crate) fn replace_children(&mut self, id: NodeId, children: Vec<NodeId>) -> Vec<NodeId> {
        self.children.insert(id, children).unwrap_or_default()
    }

    /// Where the children of the node now placing start (`placed_since`).
    pub(crate) fn base(&self) -> usize {
        self.placing.len()
    }

    pub(crate) fn note_placed(&mut self, id: NodeId) {
        self.placing.push(id);
    }

    /// The nodes placed since `base`.
    pub(crate) fn placed_since(&self, base: usize) -> &[NodeId] {
        self.placing.get(base..).unwrap_or_default()
    }

    /// Ends the node whose children started at `base`.
    pub(crate) fn end(&mut self, base: usize) {
        self.placing.truncate(base);
    }

    /// Ends a layout pass.
    pub(crate) fn clear(&mut self) {
        self.placing.clear();
    }

    /// Takes the children `id` placed since `base` as the ones it places now, answering those
    /// it placed before and no longer does, but for one another parent placed since.
    pub(crate) fn dropped_children(&mut self, id: NodeId, base: usize) -> Vec<NodeId> {
        for child in &self.placing[base..] {
            self.parents.insert(*child, id);
        }
        let placed = &self.placing[base..];
        let parents = &self.parents;
        let dropped: Vec<NodeId> = match self.children.get(&id) {
            Some(held) if held.as_slice() == placed => return Vec::new(),
            Some(held) => {
                let kept: HashSet<NodeId> = placed.iter().copied().collect();
                held.iter()
                    .copied()
                    .filter(|child| !kept.contains(child))
                    .filter(|child| parents.get(child).is_none_or(|parent| *parent == id))
                    .collect()
            }
            None => Vec::new(),
        };
        let replacement = self.placing[base..].to_vec();
        self.children.insert(id, replacement);
        dropped
    }
}

#[cfg(test)]
mod tests;
