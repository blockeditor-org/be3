use super::*;

/// Lays out `parent` placing `children`, as the document does: each child placed after the
/// parent's base, then the parent ended. Answers the children it dropped.
fn lay_out(placements: &mut Placements, parent: NodeId, children: &[NodeId]) -> Vec<NodeId> {
    let base = placements.base();
    for child in children {
        placements.note_placed(*child);
    }
    let dropped = placements.dropped_children(parent, base);
    placements.end(base);
    dropped
}

/// A panel a portal moves from one parent to another (a joined dock's bar shown in a window of
/// its own) belongs to the parent that placed it last: its old parent, laid out again without
/// it, does not drop it, so it keeps its placement and its measure. A child no other parent
/// placed since is dropped.
#[test]
fn a_node_another_parent_placed_since_is_not_dropped_by_its_old_parent() {
    let (main, portal, panel, other) = (
        NodeId::new(1, 0),
        NodeId::new(2, 0),
        NodeId::new(3, 0),
        NodeId::new(4, 0),
    );
    let mut placements = Placements::default();
    assert!(lay_out(&mut placements, main, &[panel, other]).is_empty());
    placements.clear();
    // The portal in another window places the panel, then the main window lays out again.
    assert!(lay_out(&mut placements, portal, &[panel]).is_empty());
    placements.clear();
    assert_eq!(
        lay_out(&mut placements, main, &[]),
        vec![other],
        "the main window drops only the child no one placed since"
    );
    placements.clear();
    // The portal letting go of it drops it.
    assert_eq!(lay_out(&mut placements, portal, &[]), vec![panel]);
}
