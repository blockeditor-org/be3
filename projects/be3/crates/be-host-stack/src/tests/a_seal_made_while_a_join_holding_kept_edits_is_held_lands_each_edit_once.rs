use super::*;

/// How many local edits the host keeps of `block` on the device, to give its replica again.
fn kept_edits(shared: &Shared, block: Uuid) -> usize {
    shared
        .peer
        .as_ref()
        .and_then(|peer| peer.open_edits(block))
        .map_or(0, |(_, edits)| edits.map_or(0, |(edits, _)| edits.len()))
}

/// A block reopened offline after a crash holds an edit its journal says the server ordered,
/// which no seal holds, and one the device kept that the server never answered. Reconnecting,
/// its made-up session seals what it holds while its join is on its way (held here once the
/// server answered), and an edit is made meanwhile, which waits behind the kept one; the seal
/// reaches the server (as the connection allows, or by a flush) before the replica takes the
/// join's answer. The seal counts the server's
/// order, so the journal the server answered reaches it: once the join goes on, each edit
/// lands once, none lost and none applied twice.
#[test]
fn a_seal_made_while_a_join_holding_kept_edits_is_held_lands_each_edit_once() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();

    // Ordered and in this device's journal, with no seal holding it.
    add(block, 2);
    wait_for_count(block, 3);
    wait_until("journaled the ordered edit", |shared| {
        shared.owing > 0 && shared.undurable == 0
    });

    harness.relay().stall();
    add(block, 4);
    wait_for_count(block, 7);
    wait_until("kept the edit the server has not answered", |shared| {
        kept_edits(shared, block) >= 1
    });
    // The head the seal that follows moves on from: the last before the crash, which the replica
    // opened again offline holds until it seals, whenever that is.
    let before = crate::wait_until("read the head before the crash", |shared| {
        Some(shared.peer.as_ref()?.local_head(block))
    });

    crash();
    platform::wait_for_stopped();

    harness.relay().offline(true);
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 7);

    let paused = std::sync::Arc::new(tokio::sync::Notify::new());
    let resume = std::sync::Arc::new(tokio::sync::Notify::new());
    be_block_type_host::replicas::pause_rejoin(block, paused.clone(), resume.clone());
    harness.relay().offline(false);
    retry_now();
    runtime().block_on(paused.notified());

    // The join is held with the server's answer: the made-up session has sealed the ordered edit
    // into the outbox, and an edit is made meanwhile. Whether it sealed offline as it opened or
    // only now, what is waited for is a head past the one from before the crash, with no seal
    // owed for the block, not a move of the head from wherever it was last read: a seal that
    // landed before that read would leave the wait nothing to see. The drain may send the seal
    // before it is ever seen waiting, so what waits is read in the same look.
    let (seal, sealed) = crate::wait_until("sealed what the made-up session held", |shared| {
        let peer = shared.peer.as_ref()?;
        let head = peer.local_head(block)?;
        let owed = shared
            .progress
            .owing_blocks
            .iter()
            .any(|owing| owing.block == block);
        (Some(head) != before && !owed).then(|| (head, peer.pending_commits(block)))
    });
    add(block, 8);
    wait_for_count(block, 15);
    // Asked to seal on its own, by its timer and a flush, it seals nothing more: the edit waits
    // behind the one kept from before the crash, which the server may hold already. The seal
    // itself may go to the server at any time, the connection being up (the drain the
    // reconnection started may take it), so what is read is that the device made nothing past
    // it, not whether it still waits.
    harness
        .clock
        .advance(Duration::from_millis(be_sdk_type_guest::QUIET_INTERVAL));
    let (head, waiting) = crate::wait_until("read what the device made", |shared| {
        let peer = shared.peer.as_ref()?;
        Some((peer.local_head(block), peer.pending_commits(block)))
    });
    assert_eq!(head, Some(seal), "the timer seals nothing more");
    assert!(
        waiting
            .iter()
            .all(|commit| *commit == seal || sealed.contains(commit)),
        "the timer seals nothing more: {waiting:?} waits beside {sealed:?}"
    );
    // The flush sends the seal if it still waits, so the server's head moves past the journal
    // its answer holds before the join goes on.
    flush_while_silent();
    wait_until("the server took the seal", |shared| {
        shared
            .peer
            .as_ref()
            .is_some_and(|peer| peer.known_remote_head(block) == Some(seal))
    });

    resume.notify_one();
    wait_until("rejoined and sent what this device kept", |shared| {
        shared.connected && shared.waiting == 0 && !shared.draining
    });
    flush_and_send();
    assert_eq!(count_of(block), Some(15));
    let saved = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .open::<CounterContent>(block)
            .await
            .expect("the counter opens from the server")
            .map(|counter| counter.root().value())
    });
    assert_eq!(saved, Some(15), "each edit landed once");
    // The join took the pause; none is left for another test's rejoin of the block.
    be_block_type_host::replicas::clear_rejoin_pause(block);
}
