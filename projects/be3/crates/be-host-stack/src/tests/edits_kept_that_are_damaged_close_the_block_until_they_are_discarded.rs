use super::*;

/// Edits not saved yet as the app was killed, damaged since, close their block, which says so among
/// the unsent edits at every start. Nothing of it goes until the person discards them: then it
/// opens as it was saved, and takes edits.
#[test]
fn edits_kept_that_are_damaged_close_the_block_until_they_are_discarded() {
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let directory = harness.directory.join("local");
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(directory.clone())
    };
    start(local());
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    wait_for_count(block, 2);
    flush();
    wait_until("saved the first edit", |shared| {
        shared.waiting == 0 && !shared.draining
    });
    add(block, 3);
    wait_for_count(block, 5);
    let peer = crate::wait_until("has its peer", |shared| shared.peer.clone());
    wait_until_kept(&peer, block);
    peer.write_waiting().expect("they are written");
    drop(peer);
    kill();

    // Its journal and the edits kept for its replica (`Table::JournalEntry`, `Table::OpenEdit`).
    let changed = rusqlite::Connection::open(directory.join(crate::REFS_FILE))
        .and_then(|database| {
            database.execute(
                "UPDATE refs SET value = X'' WHERE kind IN (12, 39) AND instr(key, ?1) > 0",
                [block.as_bytes()],
            )
        })
        .expect("the rows are damaged");
    assert!(changed > 0, "an edit was kept");

    let closed = || {
        wait_until("told the block is damaged", |shared| {
            let told = shared.unreadable.get(&block);
            told.is_some_and(|told| told.damaged && !told.gone && told.unsent)
        });
        let query = be_sdk_api::BlockQuery::Block(block);
        let info = crate::app_graph::answer(query);
        assert_eq!(
            info.first().and_then(|info| info.unreadable),
            Some(be_sdk_api::Unreadable::Unsent),
            "its own page offers to discard them"
        );
        wait_until("lists it among the unsent edits", |shared| {
            let mut unsent = shared.unsent.iter();
            unsent.any(|unsent| {
                unsent.block == block
                    && unsent.refused == Some(be_block_client::Unsendable::Damaged)
            })
        });
    };
    for _ in 0..2 {
        start(local());
        open(block, CounterContent::CONTENT_TYPE);
        closed();
        quit();
    }

    start(local());
    open(block, CounterContent::CONTENT_TYPE);
    closed();
    crate::discard_unsent(block);
    wait_for_count(block, 2);
    wait_until("says nothing of it any more", |shared| {
        shared.unsent.is_empty() && !shared.unreadable.contains_key(&block)
    });
    add(block, 1);
    wait_for_count(block, 3);
    quit();

    start(local());
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 3);
}
