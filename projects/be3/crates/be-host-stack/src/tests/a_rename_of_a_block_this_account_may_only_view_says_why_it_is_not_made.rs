use be_block_graph::Access;

use super::*;

/// The new name goes again, and the person is told that it was not taken.
#[test]
fn a_rename_of_a_block_this_account_may_only_view_says_why_it_is_not_made() {
    let harness = Harness::relayed();
    let shared = SharedWorkspace::new(&harness, false);
    let before = with_shared(|held| held.graph.get(shared.block).map(|node| node.metadata.name()));
    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    set_name(shared.block, Some("Mine".to_owned()));
    wait_until("kept the name", |held| held.waiting > 0);
    shared.grant(Access::View);
    harness.relay().offline(false);
    retry_now();

    noticed("you may");
    crate::wait_until("shows the name it has", |held| {
        let name = held.graph.get(shared.block).map(|node| node.metadata.name());
        (Some(name) == before && held.waiting == 0).then_some(())
    });
}
