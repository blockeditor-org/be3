use be_block_graph::Access;

use super::*;

/// The name it has stays, and the person is told why.
#[test]
fn a_rename_of_a_block_this_account_may_only_view_says_why_it_is_not_made() {
    let harness = Harness::relayed();
    let shared = SharedWorkspace::new(&harness, false);
    shared.grant(Access::View);
    shared.heard(Access::View);
    set_name(shared.block, Some("Mine".to_owned()));
    assert_eq!(
        noticed("was not renamed"),
        "A block was not renamed: you may not do that."
    );
    crate::wait_until("shows the name it has", |held| {
        let node = held.graph.get(shared.block)?;
        node.metadata.name().is_none().then_some(())
    });
}
