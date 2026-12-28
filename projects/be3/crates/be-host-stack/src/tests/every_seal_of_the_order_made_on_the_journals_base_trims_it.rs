use super::*;

/// Every seal of the server's order made on the commit its journal rests on trims the journal as
/// it, or a merge over it, wins the head: a seal the holder makes online, one a session made up
/// as the connection dropped publishes on reconnecting, the same with a seal made offline above
/// it, and the same again merged with another device's rename. Each leaves the journal on a new
/// base with nothing the server numbered past it, so a replica opening never has to look down
/// the head's seals for one made on the base (`journal_for`): above the base are only seals made
/// offline, which count the device's own order.
#[test]
fn every_seal_of_the_order_made_on_the_journals_base_trims_it() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();

    // Sealed online.
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    let mut base = trimmed(&harness, block, None);

    // Sealed in a session made up as the connection dropped, published as it comes back.
    let mut count = 1;
    for (by, above, renamed) in [(2, false, false), (4, true, false), (8, true, true)] {
        add(block, by);
        count += by;
        wait_for_count(block, count);
        wait_until("owes a seal for the edit", |shared| shared.owing > 0);
        harness.relay().offline(true);
        wait_until("noticed the server was gone", |shared| !shared.connected);
        flush();
        wait_until("sealed the edit on the device", |shared| shared.waiting > 0);
        if above {
            add(block, 16);
            count += 16;
            wait_for_count(block, count);
            flush();
            wait_until("sealed an edit offline above it", |shared| {
                shared.waiting > 1
            });
        }
        if renamed {
            runtime().block_on(async {
                harness
                    .outside_peer()
                    .await
                    .define(block, |held| {
                        held.defined
                            .extend(be_block_content::BlockMetadata::named("Renamed").defined);
                    })
                    .await
                    .expect("the counter is renamed");
            });
        }
        // Closed, so no replica rejoining moves the journal on while the outbox drains.
        close(block);
        wait_until("closed the counter offline", |shared| {
            !shared.blocks.contains_key(&block)
        });
        harness.relay().offline(false);
        retry_now();
        wait_until("reconnected and drained the outbox", |shared| {
            shared.connected && shared.waiting == 0 && !shared.draining
        });
        base = trimmed(&harness, block, base);

        open(block, CounterContent::CONTENT_TYPE);
        wait_for_count(block, count);
        flush_and_send();
        assert_eq!(count_of(block), Some(count));
    }
}

/// The server's journal of `block` moved off `before` and holds nothing the server numbered past
/// its new base, which it answers.
fn trimmed(harness: &Harness, block: Uuid, before: Option<String>) -> Option<String> {
    let journal = harness
        .server
        .journal_of(block)
        .expect("the block has a journal");
    assert_ne!(
        journal.base, before,
        "a seal made on the journal's base left the journal in place"
    );
    assert_eq!(
        journal.base_sequence, journal.sequence,
        "the server's journal holds what the seal holds past its base"
    );
    journal.base
}
