use super::*;

/// A block simulated at an access (`debug.simulate-access`) is answered at most that
/// (`access`), which every watcher of the graph hears of so its editors are told again, and
/// simulating it no more, or forgetting every simulation, lets it go.
#[test]
fn a_simulated_access_caps_a_blocks_access_and_tells_the_graphs_watchers() {
    let block = Uuid::new_v4();
    let watch = crate::ChangeWatch::new();
    let _ = watch.take();

    crate::simulate_access(block, Some(be_block_graph::Access::View));
    assert_eq!(
        crate::simulated_access(block),
        Some(be_block_graph::Access::View)
    );
    assert!(crate::access(block) <= be_block_graph::Access::View);
    let changes = watch.take();
    assert!(
        changes.graph && changes.stale && changes.blocks.contains(&block),
        "the graph's watchers hear of it, and of what its editor resolves to"
    );

    crate::simulate_access(block, Some(be_block_graph::Access::View));
    assert!(
        !watch.take().graph,
        "the same simulation again is no change"
    );

    crate::simulate_access(block, None);
    assert_eq!(crate::simulated_access(block), None);
    assert!(watch.take().graph, "nor simulating it any more");

    crate::simulate_access(block, Some(be_block_graph::Access::Join));
    crate::forget_simulated_access();
    assert_eq!(
        crate::simulated_access(block),
        None,
        "every simulation is forgotten at once"
    );
}
