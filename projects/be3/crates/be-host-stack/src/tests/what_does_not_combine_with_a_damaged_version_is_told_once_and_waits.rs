use super::*;

/// Each drain meets the damaged version again: the person hears of it once, and the menu says that
/// the changes wait here for as long as they do.
#[test]
fn what_does_not_combine_with_a_damaged_version_is_told_once_and_waits() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    flush_and_send();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let shared = stack()
        .lock()
        .unwrap()
        .as_ref()
        .map(|stack| std::sync::Arc::clone(&stack.shared))
        .expect("the stack runs");
    let peer = crate::wait_until("has its peer", |held| held.peer.clone());
    for _ in 0..2 {
        let misread = be_block_content::Misread::Damaged;
        super::super::worker::uncombined(&peer, &shared, block, misread);
    }
    let told = notices_about("What you changed stays on this device");
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(status().sync_error.as_ref(), told.first());

    harness.relay().offline(false);
    retry_now();
    wait_until("says no more of it once nothing waits", |shared| {
        shared.sync_error.is_none()
    });
}
