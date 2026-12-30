use super::*;

/// A window that closes asks about what is not saved, right after it had the stack flush: an edit
/// the flush wrote is saved, though the worker, which waits for a type module, says nothing.
#[test]
fn what_a_flush_writes_is_told_while_the_worker_waits_for_a_type_module() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();

    harness.relay().stall();
    add(block, 2);
    wait_for_count(block, 3);
    crate::wait_until("the edit waits to be written", |shared| {
        (shared.unwritten == 1).then_some(())
    });
    crate::types::hang(true);
    drop(files::plain_file(block));
    crate::wait_until("the worker waits for the module", |shared| {
        (!shared.progress.asking.is_empty()).then_some(())
    });
    take_updates();
    assert_eq!(status().unwritten, 1);

    send_flush(|_| {});
    take_updates();
    assert_eq!(status().unwritten, 0, "the edit is written");

    crate::types::hang(false);
    add(block, 1);
    wait_for_count(block, 4);
}
