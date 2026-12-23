use super::*;

/// The server's store fails as this device joins a block it holds nothing of, so there is nothing
/// to open: its editor waits, told nothing failed, and the block opens when the join is made
/// again after a while, with no reconnect.
#[test]
fn a_block_whose_first_join_is_refused_for_now_opens_once_it_succeeds() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    wait_until("connected", |shared| shared.connected && !shared.arriving);
    let block = Uuid::new_v4();
    let mut outside = Outside::counter(&harness, block);
    outside.add(4);
    outside.seal();
    outside.leave();
    let database = harness.server.directory().join("metadata.sqlite");
    let rename = |from: &str, to: &str| {
        rusqlite::Connection::open(&database)
            .and_then(|database| {
                database.busy_timeout(Duration::from_secs(10))?;
                database.execute_batch(&format!("ALTER TABLE {from} RENAME TO {to}"))
            })
            .expect("the table is renamed");
    };
    rename("block_journals", "lost_journals");
    let again = Duration::from_secs(5);
    let mut editor = Editor::<CounterContent>::attach(block);
    let due = harness.clock.now() + again;
    wait_until("the join was refused, to be made again", |shared| {
        shared.parked == Some(Some(due))
    });
    rename("lost_journals", "block_journals");
    harness.clock.advance(again);
    editor.wait("the block opens", |counter| counter.root().value() == 4);
    assert!(status().connected);
}
