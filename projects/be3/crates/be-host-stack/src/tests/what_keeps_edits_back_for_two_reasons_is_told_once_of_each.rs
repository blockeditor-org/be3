use super::*;

/// A block's edits may be kept back for more than one reason, each found again and again in turns:
/// the person hears once of each.
#[test]
fn what_keeps_edits_back_for_two_reasons_is_told_once_of_each() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    let shared = stack()
        .lock()
        .unwrap()
        .as_ref()
        .map(|stack| std::sync::Arc::clone(&stack.shared))
        .expect("the stack runs");
    let peer = crate::wait_until("has its peer", |held| held.peer.clone());
    let find = || {
        super::super::worker::not_taken(&peer, &shared, block, None);
        super::super::worker::counted_twice(&shared, block);
    };
    find();
    noticed("does not take");
    noticed("counting some edits twice");
    be_host_base::notices::clear();
    find();
    flush();
    assert_eq!(notices_about(""), [""; 0], "told again");
}
