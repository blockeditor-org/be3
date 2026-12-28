use super::*;

/// The connection drops once the server ordered an edit and before its holder sealed it: the
/// replica, handed a session the host made up, seals the edit on the device, a seal of entries
/// the server numbered. Meanwhile another device renames the counter, so that seal meets a head
/// it is not on as the outbox drains, and is merged with it. The server's journal must not stay
/// on the seal's base with the edit's entry in it under a head that holds it too: opened again on
/// that base, the replica would merge the head in on top of the entry and count the edit twice
/// (a count of 4).
#[test]
fn a_seal_made_as_the_connection_dropped_and_merged_with_a_rename_counts_its_edit_once() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();

    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    // Owed once the server ordered it; the connection drops only then, before the seal.
    wait_until("owes a seal for the edit", |shared| shared.owing > 0);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    flush();
    wait_until("sealed the edit on the device", |shared| shared.waiting > 0);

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

    harness.relay().offline(false);
    retry_now();
    wait_until(
        "reconnected and merged the seal with the rename",
        |shared| shared.connected && shared.waiting == 0 && !shared.draining,
    );
    flush_and_send();
    assert_eq!(count_of(block), Some(2));
    // The merge the drain published over the seal and the rename.
    let merged = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .remote_head(block)
            .await
            .expect("the head is read")
    });

    close(block);
    wait_until("closed the counter", |shared| {
        !shared.blocks.contains_key(&block)
    });
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("opened the counter in its session", |shared| {
        shared.blocks.contains_key(&block) && !shared.previewed.contains(&block)
    });
    // Opened on the journal's base, the seal, and told of the merge after it loaded: it shows
    // the merge's head once it took it, or counts on past 2 if it merged it in on top.
    wait_until("took the merge's head", |shared| {
        counted(shared, block).is_some_and(|count| count != 2)
            || shared.graph.get(block).and_then(|node| node.head) == merged
    });
    // Settled: a merge that counted the edit again would move on to 4.
    flush_and_send();
    assert_eq!(count_of(block), Some(2));

    let saved = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .open::<CounterContent>(block)
            .await
            .expect("the counter opens from the server")
            .map(|counter| counter.root().value())
    });
    assert_eq!(saved, Some(2));
}
