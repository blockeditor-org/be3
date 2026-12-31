use super::*;
use be_block_content::{SEARCH_INDEX, be_block_model::BlockRef};
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

use crate::search::SearchAsk;

/// Waits until a search for `text` answers with one block, every queued edit indexed.
fn finds(text: &str) {
    let ask = SearchAsk {
        text: text.to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {text:?}"), |shared| {
        let answer = shared.search.answer(&ask)?;
        (answer.complete && answer.hits.len() == 1).then_some(())
    });
}

/// Also when another device wrote the workspace's index since this one read it.
#[test]
fn what_is_written_offline_is_found_by_search() {
    let harness = Harness::relayed();
    harness.connect();
    let workspace = Uuid::new_v4();
    let named = be_block_content::BlockMetadata::named;
    create(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        BlockParent::Root,
        named("Team"),
        None,
        false,
    );
    let note = |text: &str| {
        create(
            Uuid::new_v4(),
            TextContent::CONTENT_TYPE,
            BlockParent::Block(workspace),
            named("Note"),
            Some(TextBlock::of(text).written()),
            false,
        );
    };
    note("quinces");
    finds("quinces");

    let index = crate::wait_until("named the workspace's search index", |shared| {
        let BlockRef(index) = shared.graph.get(workspace)?.metadata.get(&SEARCH_INDEX)?;
        (shared.connected && shared.waiting == 0).then_some(index)
    });
    let other = Device::past_the_relay(&harness);
    let remote = |shared: &crate::worker::Shared| {
        let peer = shared.peer.as_ref().expect("a peer");
        peer.known_remote_head(index)
    };
    // The second time, what this device holds is its own index on what the other wrote.
    for (theirs, ours) in [("damsons", "medlars"), ("greengages", "sloes")] {
        // Another device writes the index last, and nothing here reads what it wrote.
        want_searches(Owner::Host, Vec::new());
        let head = with_shared(remote).flatten();
        other.index_note(workspace, index, theirs);
        wait_until("heard of the index's new head", |shared| {
            remote(shared) != head
        });
        harness.relay().offline(true);
        wait_until("noticed the server was gone", |shared| !shared.connected);
        note(ours);
        finds(ours);
        finds("quinces");

        harness.relay().offline(false);
        for text in ["quinces", theirs, ours] {
            finds(text);
        }
        wait_until("sent what waited", |shared| {
            shared.connected && shared.waiting == 0
        });
    }
}
