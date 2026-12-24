use super::*;
use be_block_content::SEARCH_INDEX;
use be_block_graph::{Access, BlockParent};
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

/// A shared workspace has no index when this device goes offline and makes it one, while the
/// sharer makes this account a viewer: only what a person wrote is left unsent, and the index is
/// made anew once this account may edit the workspace again.
#[test]
fn a_search_index_the_server_refuses_to_make_is_no_unsent_edit() {
    let harness = Harness::relayed();
    let (peer, runtime, public) = sharer(&harness);
    with_shared_mut(|shared| shared.search.off = true);
    let workspace = runtime.block_on(async {
        let workspace = peer.create::<WorkspaceContent>(BlockParent::Root).await;
        let workspace = workspace.expect("the sharer makes a workspace");
        peer.share(workspace, harness.account, Access::Edit, &public)
            .await
            .expect("the sharer shares it");
        workspace
    });
    ask_for(vec![Query::Roots, Query::Shared]);
    let access = |access: Access| {
        crate::wait_until("heard what it may do with the workspace", move |held| {
            let node = held.graph.get(workspace)?;
            (node.access == access && !node.locked && held.waiting == 0).then_some(())
        });
    };
    access(Access::Edit);

    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    with_shared_mut(|shared| shared.search.off = false);
    let note = Uuid::new_v4();
    create(
        note,
        TextContent::CONTENT_TYPE,
        BlockParent::Block(workspace),
        be_block_content::BlockMetadata::named("Note"),
        Some(TextBlock::of("medlars").written()),
        false,
    );
    wait_until("made an index, which the server has yet to take", |held| {
        held.search.untaken == 1
    });
    let grant = |access| {
        runtime
            .block_on(peer.grant(workspace, harness.account, access))
            .expect("the sharer changes what this account may do");
    };
    grant(Access::View);
    harness.relay().offline(false);
    retry_now();
    access(Access::View);
    let listed = crate::wait_until("set what was made meanwhile aside", |held| {
        let listed: Vec<Uuid> = held.unsent.iter().map(|unsent| unsent.block).collect();
        (!listed.is_empty()).then_some(listed)
    });
    assert_eq!(listed, [note]);

    grant(Access::Edit);
    crate::wait_until("named an index", |held| {
        let node = held.graph.get(workspace)?;
        (held.waiting == 0 && node.metadata.contains(&SEARCH_INDEX)).then_some(())
    });
}
