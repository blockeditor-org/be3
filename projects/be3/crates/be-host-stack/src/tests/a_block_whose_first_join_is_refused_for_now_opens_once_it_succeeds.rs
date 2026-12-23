use super::*;

/// The server's store fails as this device joins a block it holds nothing of, so there is nothing
/// to open. Its editor loads while the join is made again after 5 s and 10 s, and is told why once
/// the third fails too. The join is made on, with no reconnect, and once it succeeds the block
/// opens and its editor no longer shows it as failed.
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
    let mut editor = Editor::<CounterContent>::attach(block);
    for (wait, failed) in [(5, false), (10, false), (20, true)] {
        let due = harness.clock.now() + Duration::from_secs(wait);
        wait_until("the join was refused, to be made again", |shared| {
            shared.parked == Some(Some(due))
        });
        // The worker parks once it handled the refusal, so what it told the editor of it is here.
        editor.pump();
        assert!(editor.mirror.content().is_none(), "it shows as loading");
        assert_eq!(editor.mirror.failure().is_some(), failed);
        if failed {
            rename("lost_journals", "block_journals");
        }
        harness.clock.advance(Duration::from_secs(wait));
    }
    editor.wait("the block opens", |counter| counter.root().value() == 4);
    assert_eq!(editor.mirror.failure(), None);
    assert!(status().connected);
}
