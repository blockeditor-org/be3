//! The test ids nodes are given (`@test_id`), both ways: the nodes each id names, and the ids
//! each node has.

use beui_types::NodeId;
use be_lib_stable_hash::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct NodeTestIds {
    named: HashMap<String, Vec<NodeId>>,
    owned: HashMap<NodeId, Vec<String>>,
}

impl NodeTestIds {
    pub(crate) fn of(&self, id: NodeId) -> &[String] {
        self.owned.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Gives `id` the test id; whether it is new to the node.
    pub(crate) fn set(&mut self, id: NodeId, test_id: String) -> bool {
        let named = self.named.entry(test_id.clone()).or_default();
        if !named.contains(&id) {
            named.push(id);
        }
        let owned = self.owned.entry(id).or_default();
        if owned.iter().any(|existing| *existing == test_id) {
            return false;
        }
        owned.push(test_id);
        true
    }

    pub(crate) fn clear(&mut self, id: NodeId, test_id: &str) {
        if let Some(owned) = self.owned.get_mut(&id) {
            owned.retain(|existing| existing != test_id);
            if owned.is_empty() {
                self.owned.remove(&id);
            }
        }
        self.unname(id, test_id);
    }

    /// Forgets every test id of a node that has gone.
    pub(crate) fn forget(&mut self, id: NodeId) {
        for test_id in self.owned.remove(&id).unwrap_or_default() {
            self.unname(id, &test_id);
        }
    }

    /// The nodes in `live` the test id names.
    pub(crate) fn named_in(&self, test_id: &str, live: &HashSet<NodeId>) -> Vec<NodeId> {
        self.named
            .get(test_id)
            .into_iter()
            .flatten()
            .copied()
            .filter(|node| live.contains(node))
            .collect()
    }

    fn unname(&mut self, id: NodeId, test_id: &str) {
        if let Some(named) = self.named.get_mut(test_id) {
            named.retain(|node| *node != id);
            if named.is_empty() {
                self.named.remove(test_id);
            }
        }
    }
}
