use super::*;

/// `chains` chains of `depth` text inputs, one under another, each selecting the run at its
/// chain's bottom, under one root: the nodes and the root's id.
fn chains(chains: u64, depth: u64) -> (Vec<(u64, Node)>, u64) {
    let root = chains * (depth + 1) + 1;
    let mut nodes = Vec::new();
    let mut tops = Vec::new();
    for chain in 0..chains {
        let first = chain * (depth + 1) + 1;
        let bottom = first + depth;
        tops.push(first);
        for id in first..bottom {
            let mut node = input("Chain", &[bottom], 1);
            node.set_children(vec![NodeId(id + 1)]);
            nodes.push((id, node));
        }
        nodes.push((bottom, run("x")));
    }
    nodes.push((root, parent(Role::Group, &tops)));
    (nodes, root)
}

#[test]
fn a_tree_too_deep_is_refused_and_selections_are_checked_in_linear_time() {
    // AccessKit's adapters filter each node through its ancestors, so a tree deeper than
    // MAX_DEPTH is refused: found once taken, it leaves the graft empty.
    let (nodes, root) = chains(1, 50_000);
    let mut graft = Graft::new(6);
    assert_eq!(
        graft.update(update(nodes, Some(root), root), &[]),
        Err(InvalidTree::TooDeep { limit: MAX_DEPTH })
    );
    let grafted = graft.grafted(placing(None, Vec2::ZERO), true, true);
    assert_eq!(grafted.nodes.len(), 1, "only the pane is left");

    // As deep as it may go, many times over: whether each selection's ends are runs under its
    // node is a lookup in one walk of the tree a shape (`Graft::order`), not a walk up from each
    // end, which would take the square of the depth.
    let depth = MAX_DEPTH as u64 - 2;
    let (nodes, root) = chains(100, depth);
    let started = std::time::Instant::now();
    let mut graft = Graft::new(6);
    graft
        .update(update(nodes, Some(root), root), &[])
        .expect("chains as deep as a tree may go are a tree");
    let grafted = graft.grafted(placing(None, Vec2::ZERO), true, true);
    let elapsed = started.elapsed();
    assert_eq!(
        grafted
            .nodes
            .iter()
            .filter(|(_, node)| node.text_selection().is_some())
            .count() as u64,
        100 * depth,
        "every container's selection is sent"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "{} selections down chains take {elapsed:?}",
        100 * depth
    );
}
