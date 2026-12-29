use super::*;

/// Each drain meets the damaged version again: the person hears of it once, and the menu says that
/// the changes wait here for as long as they do.
#[test]
fn what_does_not_combine_with_a_damaged_version_is_told_once_and_waits() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    add(block, 1);
    wait_for_count(block, 2);
    flush();
    wait_until("kept the edit", |shared| shared.waiting > 0);
    let shared = stack()
        .lock()
        .unwrap()
        .as_ref()
        .map(|stack| std::sync::Arc::clone(&stack.shared))
        .expect("the stack runs");
    let peer = crate::wait_until("has its peer", |held| held.peer.clone());
    let misread = be_block_content::Misread::Damaged;
    super::super::worker::uncombined(&peer, &shared, block, misread);
    let told = noticed("What you changed stays on this device");
    be_host_base::notices::clear();
    super::super::worker::uncombined(&peer, &shared, block, misread);
    flush();
    assert_eq!(notices_about("What you changed"), [""; 0], "told again");
    wait_until("the menu says so", |shared| {
        shared.sync_error.as_ref() == Some(&told)
    });

    harness.relay().offline(false);
    retry_now();
    wait_until("says no more of it once nothing waits", |shared| {
        shared.sync_error.is_none()
    });
}
