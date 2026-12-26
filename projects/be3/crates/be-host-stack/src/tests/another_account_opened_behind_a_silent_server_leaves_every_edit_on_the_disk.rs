use super::*;

/// Signing out, another account and another organization stop the stack from its host's thread
/// (`stop`), which writes first and only then gives the server a while.
#[test]
fn another_account_opened_behind_a_silent_server_leaves_every_edit_on_the_disk() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    let peer = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("the stack has a peer");

    harness.relay().stall();
    add(block, 2);
    wait_for_count(block, 3);
    wait_until("kept the edit", |shared| shared.undurable == 0);
    assert!(peer.edits_wait(block));
    assert!(status().unsaved > 0, "an edit yet to be written is unsaved");
    wait_out(stop_and_wait);
    assert!(!peer.any_waits(), "written as it stops");

    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 3);
}
