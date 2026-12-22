use super::*;

/// A block whose replica found its head's objects not to be had (here the server went away as
/// it read them) waits to open again, and exporting it fails at once with "not available yet"
/// rather than read what is stored or wait.
#[test]
fn a_block_whose_replica_waits_for_its_heads_objects_does_not_export() {
    let harness = Harness::relayed().on_manual_clock();
    let block = Uuid::new_v4();
    let other = runtime();
    other.block_on(async {
        let outside = harness.outside_peer().await;
        outside
            .ensure::<CounterContent>(block, be_block_graph::BlockParent::Root)
            .await
            .expect("the block is created");
        let mut counter = CounterContent::default();
        counter.apply(&Counter::add(1));
        outside
            .save(block, &counter, None)
            .await
            .expect("the head is saved");
    });

    harness.connect();
    // The worker reads what the head references as it learns of it, which asks where to
    // download the head's objects too: once that is read, the replica's load is the only reader
    // left to ask.
    wait_until("read what the block's head references", |shared| {
        shared
            .graph
            .get(block)
            .is_some_and(|node| node.head.is_some() && node.references.is_some())
    });
    // Its join is slow, so it opens on the head it knows, whose objects it asks the server for;
    // the server goes before it answers.
    harness.relay().hold_answers(true);
    let asked = |query: fn(&be_block_protocol::Query) -> bool| {
        harness.relay().count(move |method, args| {
            method == be_block_protocol::server::__args::SERVER_READ
                && be_wasm_ops::wire::decode::<
                    be_wasm_ops::wire::Schema,
                    be_block_protocol::server::__args::ServerReadArgs,
                >(args)
                .is_some_and(|asked| query(&asked.query))
        })
    };
    let mut joins = asked(|query| matches!(query, be_block_protocol::Query::Session { .. }));
    let mut downloads =
        asked(|query| matches!(query, be_block_protocol::Query::DownloadUrls { .. }));
    hold(block, CounterContent::CONTENT_TYPE);
    runtime()
        .block_on(joins.wait_for(|joins| *joins > 0))
        .expect("holding the block asked to join its session");
    harness.clock.advance(be_block_type_host::EARLY_OPEN);
    runtime()
        .block_on(downloads.wait_for(|downloads| *downloads > 0))
        .expect("the replica asked where to download its head's objects");
    harness.relay().offline(true);

    // Its read fails once the server is gone, however long that takes under load: then the
    // replica waits to open again, and an export asked of it fails at once.
    wait_until("the replica waits for its head's objects", |shared| {
        shared.not_yet.contains(&block)
    });
    let (sender, receiver) = std::sync::mpsc::channel();
    export(block, move |exported| {
        let _ = sender.send(exported);
    });
    let exported = receiver
        .recv()
        .expect("the export answers")
        .expect_err("the export fails");
    assert!(exported.contains("not available yet"), "{exported}");
}
