use super::*;

/// Put in the background or closed, the device writes what it keeps before it asks its worker for
/// anything: that one may wait on a server gone silent until the process has ended.
#[test]
fn what_waits_is_written_as_the_app_goes_away_whatever_the_worker_waits_for() {
    let harness = Harness::start().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    flush_and_send();
    let peer = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("the stack has a peer");
    add(block, 1);
    wait_for_count(block, 1);
    wait_until("kept the edit", |shared| shared.undurable == 0);
    assert!(peer.edits_wait(block));

    // The worker takes no command.
    crate::worker::hold_saves(true);
    let kept = background();
    assert!(!peer.any_waits(), "written though the worker heard nothing");
    assert!(!kept());
    crate::worker::hold_saves(false);
    wait_until("answered", |_| kept());
}
