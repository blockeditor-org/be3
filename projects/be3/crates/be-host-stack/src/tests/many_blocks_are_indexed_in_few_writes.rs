use super::*;
use be_block_content::SEARCH_INDEX;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

/// Each write to an index is a commit of it, so what waits together, as what
/// a catch-up lists does, is written together.
#[test]
fn many_blocks_are_indexed_in_few_writes() {
    let mut harness = Harness::start();
    harness.connect();
    let team = Uuid::new_v4();
    create(
        team,
        WorkspaceContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Team"),
        None,
        false,
    );
    wait_until("named its index", |shared| {
        let named = shared.graph.get(team);
        named.is_some_and(|node| node.metadata.get(&SEARCH_INDEX).is_some())
    });
    flush_and_send();
    let before = crate::wait_until("indexed it", |shared| {
        let search = &shared.search;
        search
            .indexed()
            .then_some((search.blocks_written, search.batches_written))
    });

    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);
    harness.start_server();
    let other = Device::online(&harness);
    other.runtime.block_on(async {
        let peer = std::sync::Arc::clone(&other.peer.borrow());
        for _ in 0..100 {
            let note = Uuid::new_v4();
            peer.create_with_id::<TextContent>(note, be_block_graph::BlockParent::Block(team))
                .await
                .expect("the other device makes a note");
            peer.save(note, &TextBlock::of("quinces in the cellar"), None)
                .await
                .expect("the other device saves it");
        }
        peer.drain(|_| false)
            .await
            .expect("the other device publishes them");
    });
    // The host may have come back before the notes were published.
    harness.stop_server();
    wait_until("noticed the server was gone again", |shared| {
        !shared.connected
    });
    harness.start_server();
    retry_now();
    let after = crate::wait_until("indexed them", |shared| {
        let search = &shared.search;
        let all = search.indexed() && search.blocks_written >= before.0 + 100;
        all.then_some(search.batches_written)
    });
    let batches = after - before.1;
    assert!(batches <= 20, "{batches} writes for 100 blocks");
}
