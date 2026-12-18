//! Checks of the accessibility trees an app hands its platform.

use std::collections::HashMap;

use accesskit::{NodeId as AccessNodeId, TreeUpdate};

/// A child `update` lists twice, with the two nodes listing it (the same node twice when it
/// lists the child twice), which accesskit rejects ("TreeUpdate includes duplicate child"), so a
/// platform adapter panics on it: a node has at most one parent in an update.
pub fn duplicate_child(update: &TreeUpdate) -> Option<(AccessNodeId, AccessNodeId, AccessNodeId)> {
    let mut parents: HashMap<AccessNodeId, AccessNodeId> = HashMap::new();
    for (parent, node) in &update.nodes {
        for child in node.children() {
            if let Some(first) = parents.insert(*child, *parent) {
                return Some((*child, first, *parent));
            }
        }
    }
    None
}

