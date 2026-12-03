use super::*;

/// How many containers the chain holds.
const DEPTH: u64 = 50_000;

#[test]
fn selections_down_a_long_chain_are_checked_in_linear_time() {
    // Whether a selection's ends are runs under its node is known from one walk of the tree a
    // shape (`Graft::order`), not a walk up from each end: a chain of containers, each
    // selecting the run at its bottom, would otherwise take time in the square of its depth.
    let mut nodes: Vec<(u64, Node)> = (1..=DEPTH)
        .map(|id| (id, input("Chain", &[DEPTH + 1], 1)))
        .collect();
    for (id, node) in &mut nodes {
        node.set_children(vec![NodeId(*id + 1)]);
    }
    nodes.push((DEPTH + 1, run("x")));
    let started = std::time::Instant::now();
    let mut graft = Graft::new(6);
    graft
        .update(update(nodes, Some(1), 1))
        .expect("a chain is a tree");
    let grafted = graft.grafted(placing(None, Vec2::ZERO), true, true);
    let elapsed = started.elapsed();
    assert_eq!(
        grafted
            .nodes
            .iter()
            .filter(|(_, node)| node.text_selection().is_some())
            .count() as u64,
        DEPTH,
        "every container's selection is sent"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "{DEPTH} selections down a chain take {elapsed:?}"
    );
}
