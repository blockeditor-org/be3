use super::*;

/// Another device takes a member's access back with a record this build does not know, so the app
/// asks to be updated. What is typed into the open block meanwhile is kept across restarts and
/// not sent, and goes out once the record reads, under a key the member never gets.
#[test]
fn what_is_typed_while_a_log_waits_for_an_update_survives_a_restart() {
    let harness = Harness::relayed();
    let personal = harness.connect_personal();
    let member = Member::join(&harness, personal, "bob@example.com", "Bob");
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    set_access(
        block,
        member.account(),
        be_block_graph::Access::Edit,
        |_| {},
    );
    flush_and_send();
    let runtime = runtime();
    let reads = || {
        member
            .runtime
            .block_on(member.peer.open::<CounterContent>(block))
    };
    assert!(matches!(reads(), Ok(Some(counter)) if counter.root().value() == 1));

    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let mine = runtime.block_on(outside_peer(
        harness.outside_config().organization(Some(personal)),
    ));
    runtime
        .block_on(mine.grant(block, member.account(), be_block_graph::Access::None))
        .expect("the other device takes the access back");
    let log = runtime.block_on(mine.access_log(block)).unwrap();
    harness
        .relay()
        .serve_as_newer(Some(&log.last().unwrap().record));
    harness.relay().offline(false);
    retry_now();
    wait_until("connected again", |held| held.connected && !held.arriving);

    add(block, 2);
    wait_for_count(block, 3);
    let kept = |held: &Shared| {
        held.peer
            .as_ref()
            .and_then(|peer| peer.open_edits(block))
            .is_some_and(|(_, edits)| edits.is_ok_and(|(edits, _)| edits.len() == 1))
    };
    wait_until("kept what was typed", kept);
    let on_server = || {
        runtime
            .block_on(mine.open::<CounterContent>(block))
            .unwrap()
            .map(|counter| counter.root().value())
    };
    crash();
    platform::wait_for_stopped();
    assert_eq!(on_server(), Some(1), "nothing is sent meanwhile");

    harness.relay().serve_as_newer(None);
    harness.start_in(personal);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 3);
    wait_until("rejoined and drained the outbox", |held| {
        held.connected && !held.arriving && held.waiting == 0 && !held.draining
    });
    flush_and_send();
    assert_eq!(on_server(), Some(3));
    assert!(reads().is_err(), "the member still reads the block");
}
