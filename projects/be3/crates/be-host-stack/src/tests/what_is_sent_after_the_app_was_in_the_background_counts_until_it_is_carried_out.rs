use super::*;

/// Closing asks about edits the worker has yet to take, one made after the app came back from the
/// background as much as any.
#[test]
fn what_is_sent_after_the_app_was_in_the_background_counts_until_it_is_carried_out() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    let kept = background();
    crate::wait_until("the device holds the edit", |_| kept().then_some(()));

    crate::types::hang(true);
    drop(files::plain_file(block));
    crate::wait_until("the worker waits for the module", |shared| {
        (!shared.progress.asking.is_empty()).then_some(())
    });
    add(block, 1);
    take_updates();
    let (sent, counted) =
        with_stack(|stack| (stack.pending(), stack.pending_changes())).expect("a stack runs");
    assert!(sent >= 2, "the edit waits behind the file: {sent}");
    assert_eq!(counted, sent);

    crate::types::hang(false);
    wait_for_count(block, 2);
}
