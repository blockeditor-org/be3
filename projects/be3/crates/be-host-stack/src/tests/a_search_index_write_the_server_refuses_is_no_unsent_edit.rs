use super::*;
use be_block_graph::{Access, BlockParent};
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

use crate::search::SearchAsk;

/// Waits until a search for `text` answers with `count` blocks, every queued edit indexed.
fn finds(text: &str, count: usize) {
    let ask = SearchAsk {
        text: text.to_owned(),
        within: None,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {text:?} {count} times"), |shared| {
        let answer = shared.search.answer(&ask)?;
        (answer.complete && answer.hits.len() == count).then_some(())
    });
}

/// Only the note is listed as not sent, and once it is restored it is found as it was before.
#[test]
fn a_search_index_write_the_server_refuses_is_no_unsent_edit() {
    let harness = Harness::relayed();
    let (peer, runtime, public) = sharer(&harness);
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
            (node.access == access && held.waiting == 0).then_some(())
        });
    };
    access(Access::Edit);
    let note = |text: &str| {
        let block = Uuid::new_v4();
        create(
            block,
            TextContent::CONTENT_TYPE,
            BlockParent::Block(workspace),
            be_block_content::BlockMetadata::named("Note"),
            Some(TextBlock::of(text).written()),
            false,
        );
        block
    };
    note("quinces");
    finds("quinces", 1);
    access(Access::Edit);

    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let written = note("medlars");
    finds("medlars", 1);
    let grant = |access| {
        runtime
            .block_on(peer.grant(workspace, harness.account, access))
            .expect("the sharer changes what this account may do");
    };
    grant(Access::View);
    harness.relay().offline(false);
    retry_now();
    access(Access::View);
    let listed = crate::wait_until("set the edits made meanwhile aside", |held| {
        let listed: Vec<Uuid> = held.unsent.iter().map(|unsent| unsent.block).collect();
        (!listed.is_empty()).then_some(listed)
    });
    assert_eq!(listed, [written]);
    assert_eq!(
        crate::wait_until("read what was told", |held| Some(held.sync_error.clone())),
        None
    );

    grant(Access::Edit);
    access(Access::Edit);
    crate::restore_unsent(written);
    finds("medlars", 1);
    finds("quinces", 1);
}
