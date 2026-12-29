use super::*;

/// An edit is unsaved until this device keeps it: once its replica's kept edits hold it on the
/// disk, a crash would not lose it, so it is saved though the server's answers are held and the server's order
/// may not hold it yet.
#[test]
fn an_edit_counts_as_unsaved_until_the_device_keeps_it_though_the_server_does_not_answer() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();

    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    lost_now();
    assert_eq!(status().unsaved, 0);

    harness.relay().hold_answers(true);
    let mut log_reads = harness.relay().count(|method, args| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                .is_some_and(|asked| matches!(asked.query, be_block_protocol::Query::Log { .. }))
    });
    add(block, 3);
    assert!(status().unsaved > 0, "an edit not yet taken is unsaved");
    // The block's first edit is sealed under its key, which the access logs it is judged by are
    // read for first (`Peer::bounded_read`): with the server silent, each read gives up after
    // `LOG_READ_LIMIT` on the stack's clock and the key is judged by what the device kept.
    let handover =
        with_stack(|stack| std::sync::Arc::clone(&stack.handover)).expect("the stack is running");
    let mut waited_out = 0;
    runtime().block_on(async {
        while with_shared(|shared| counted(shared, block)).flatten() != Some(3) {
            let shown = handover.shown();
            let seen = waited_out;
            let read = log_reads.wait_for(move |reads| *reads > seen);
            if let futures_util::future::Either::Left((Ok(reads), _)) =
                futures_util::future::select(
                    std::pin::pin!(read),
                    std::pin::pin!(handover.shown_past(shown)),
                )
                .await
            {
                // Each read's limit was set as it was sent: one move covers every read so far.
                waited_out = *reads;
                drop(reads);
                harness.clock.advance(be_block_client::peer::LOG_READ_LIMIT);
            }
        }
    });
    wait_for_count(block, 3);
    wait_until("kept the edit on the device's disk", |held| {
        harness.clock.advance(crate::worker::WRITTEN_AFTER);
        held.undurable == 0 && held.unwritten == 0
    });
    assert_eq!(status().unsaved, 0, "a kept edit is saved, answered or not");
    assert!(
        with_shared(|held| held.peer.as_ref().and_then(|peer| peer.open_edits(block)))
            .flatten()
            .is_some(),
        "its replica's kept edits hold it"
    );

    harness.relay().hold_answers(false);
    assert_eq!(lost_now(), 0);
}
