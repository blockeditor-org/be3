//! Removing nodes: a subtree leaves the arena, its parent and every record the document keeps
//! of it.

use super::*;

impl Document {
    pub fn remove_node(&mut self, id: NodeId) {
        self.remove_nodes(&[id]);
    }

    pub(super) fn remove_nodes(&mut self, ids: &[NodeId]) {
        let leaving: HashSet<NodeId> = ids.iter().copied().collect();
        let mut parents: HashMap<NodeId, Vec<NodeId>> = HashMap::default();
        for &id in ids {
            if let Some(parent) = self
                .arena
                .parent(id)
                .filter(|parent| !leaving.contains(parent))
            {
                parents.entry(parent).or_default().push(id);
            }
        }
        for &id in ids {
            self.remove_subtree(id);
        }
        for (parent, children) in parents {
            self.unlink_children(parent, &children);
        }
    }

    pub(super) fn unlink_children(&mut self, parent: NodeId, children: &[NodeId]) {
        if !self.arena.contains(parent) {
            return;
        }
        let held: HashSet<NodeId> = self.arena.get(parent).children().into_iter().collect();
        let children: Vec<NodeId> = children
            .iter()
            .copied()
            .filter(|child| held.contains(child))
            .collect();
        if children.is_empty() {
            return;
        }
        let element = self.arena.get_mut(parent);
        for child in children {
            element.remove_child(child);
        }
    }

    pub(super) fn remove_subtree(&mut self, id: NodeId) {
        if !self.arena.contains(id) {
            return;
        }
        let mut dropped = Vec::new();
        let rects = Rc::clone(&self.rects);
        self.drop_placement(id, &rects, &mut dropped);
        let returning = self.returns_on_removal(id);
        let unfocused = self
            .input
            .focused
            .filter(|focused| self.is_within(*focused, id));
        if let Some(focused) = unfocused {
            self.keep_removed_focus(focused);
            self.set_focused(None);
        }
        let mut removed = Vec::new();
        self.detach_subtree(id, &mut removed);
        for node in dropped {
            self.release_placement(node);
        }
        if let Some(survivor) = unfocused.filter(|node| self.arena.contains(*node)) {
            self.set_focusable_focused(survivor, false);
        }
        if let Some(returning) = returning {
            self.return_removed_focus(returning);
        }
        drop(removed);
    }

    pub(super) fn detach_subtree(&mut self, id: NodeId, removed: &mut Vec<Box<dyn Element>>) {
        if !self.arena.contains(id) {
            return;
        }
        let element = self.arena.get(id);
        let borrowed = element.borrowed();
        let children = element.children();
        let held: Vec<NodeId> = borrowed
            .iter()
            .copied()
            .filter(|child| self.portal_holders.get(child).map(|portal| portal.id()) == Some(id))
            .collect();
        self.release_portal(id, &borrowed);
        for child in held {
            self.release_forgotten(child);
        }
        for child in children {
            if borrowed.contains(&child) || self.arena.owned(child) {
                continue;
            }
            self.detach_subtree(child, removed);
        }
        let mut element = self.arena.take(id);
        element.detached(self);
        self.arena.put_back(id, element);
        removed.extend(self.arena.remove(id));
        self.forget_layer(id);
        self.forget_focus_scope(id);
        self.paint_cache.borrow_mut().forget(id);
        self.measures.forget(id);
        self.measurements.forget(id);
        self.components.forget(id);
        self.placements.forget_children(id);
        self.placed_pass.remove(&id);
        self.press_claimants.remove(&id);
        self.effect_panes.remove(&id);
        self.press_focus.get_mut().forget(id);
        self.raised.remove(&id);
        self.handled_texts.remove(&id);
        self.drawing_surfaces.remove(&id);
        self.every_sample_surfaces.remove(&id);
        self.outside_watchers.remove(&id);
        self.reached_pass.remove(&id);
        self.reveals.remove(&id);
        self.accessibility.remove(&id);
        self.accessibility_ranks.remove(&id);
        self.descriptions.remove(&id);
        self.described_for.remove(&id);
        self.accessibility_tree.get_mut().forget(id, &self.arena);
        self.test_ids.forget(id);
        for cell in self.node_refs.remove(&id).unwrap_or_default() {
            if let Some(cell) = cell.upgrade()
                && cell.get() == Some(id)
            {
                cell.set(None);
            }
        }
        if self.root == Some(id) {
            self.root = None;
        }
        if self.input.focused == Some(id) {
            self.set_focused(None);
        }
        if self.input.focus_before == Some(id) {
            self.input.focus_before = None;
        }
        if self.input.focus_wanted == Some(id) {
            self.input.focus_wanted = None;
        }
        if self.input.activated == Some(id) {
            self.input.activated = None;
        }
    }
}
