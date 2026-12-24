use super::*;
use be_block_content::{SEARCH_INDEX, be_block_model::BlockRef};
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

/// What this device indexes as it makes it lies past its index's watermark, so the next
/// connection's catch-up lists all of it again.
#[test]
fn a_catch_up_writes_no_block_its_index_holds_already() {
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
    let index = crate::wait_until("named its index", |shared| {
        let BlockRef(index) = shared.graph.get(team)?.metadata.get(&SEARCH_INDEX)?;
        Some(index)
    });
    for name in ["Quinces", "Medlars", "Damsons"] {
        create(
            Uuid::new_v4(),
            TextContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Block(team),
            be_block_content::BlockMetadata::named(name),
            Some(TextBlock::of("in the cellar").written()),
            false,
        );
    }
    flush_and_send();
    let (written, settled) = crate::wait_until("indexed them", |shared| {
        let search = &shared.search;
        let all = search.indexed() && search.blocks_written >= 3 && shared.waiting == 0;
        all.then(|| {
            (
                search.blocks_written,
                search.settled_at.get(&index).copied(),
            )
        })
    });

    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);
    harness.start_server();
    retry_now();
    crate::wait_until("caught up past them", |shared| {
        let now = shared.search.settled_at.get(&index).copied();
        (now > settled && shared.search.indexed()).then_some(())
    });

    let after = crate::wait_until("read the count", |shared| {
        Some(shared.search.blocks_written)
    });
    assert_eq!(after, written);
}
