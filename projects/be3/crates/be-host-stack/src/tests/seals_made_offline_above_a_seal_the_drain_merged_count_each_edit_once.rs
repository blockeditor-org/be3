use super::*;

/// The counter is saved once; then the connection drops after the server ordered an edit and
/// before its holder sealed it: the replica seals the edit on the device in a session the host
/// made up, a seal of entries the server numbered, and two more edits made offline are sealed
/// above it. Meanwhile another device renames the counter, so the drain merges the newest of
/// those seals with the rename. The merge trims the server's journal to the first seal, the
/// newest waiting one that carries a journal seal, which it holds: left on that seal's base, the
/// journal would hold the first edit's entry under a head that holds it too, and the replica
/// opened again would count it twice (13, not 11).
#[test]
fn seals_made_offline_above_a_seal_the_drain_merged_count_each_edit_once() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();

    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    add(block, 2);
    // Owed once the server ordered it; the connection drops only then, before the seal.
    wait_until("owes a seal for the edit", |shared| shared.owing > 0);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    flush();
    wait_until("sealed the edit on the device", |shared| shared.waiting > 0);
    add(block, 3);
    wait_for_count(block, 6);
    flush();
    wait_until("sealed the second edit offline", |shared| {
        shared.waiting > 1
    });
    add(block, 5);
    wait_for_count(block, 11);
    flush();
    wait_until("sealed the third edit offline", |shared| shared.waiting > 2);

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

    // Closed, so no replica rejoining moves the journal on: only the merge trims it.
    close(block);
    wait_until("closed the counter offline", |shared| {
        !shared.blocks.contains_key(&block)
    });
    harness.relay().offline(false);
    retry_now();
    wait_until(
        "reconnected and merged the seals with the rename",
        |shared| shared.connected && shared.waiting == 0 && !shared.draining,
    );
    let merged = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .remote_head(block)
            .await
            .expect("the head is read")
    });

    open(block, CounterContent::CONTENT_TYPE);
    wait_until("opened the counter in its session", |shared| {
        shared.blocks.contains_key(&block) && !shared.previewed.contains(&block)
    });
    // Opened on the journal's base, the first seal, and told of the merge after it loaded: it
    // shows the merge's head once it took it, or counts on past 11 if it merged it in on top.
    wait_until("took the merge's head", |shared| {
        counted(shared, block).is_some_and(|count| count != 11)
            || shared.graph.get(block).and_then(|node| node.head) == merged
    });
    // Settled: a merge that counted the first edit again would move on to 13.
    flush_and_send();
    assert_eq!(count_of(block), Some(11));

    let saved = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .open::<CounterContent>(block)
            .await
            .expect("the counter opens from the server")
            .map(|counter| counter.root().value())
    });
    assert_eq!(saved, Some(11));
}
