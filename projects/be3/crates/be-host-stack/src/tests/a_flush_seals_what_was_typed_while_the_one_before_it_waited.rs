use super::*;
use be_type_text::TextContent;

/// A flush asked for while the one before it waits for a type module that hangs seals what was
/// typed in between once the server ordered it, as the first one did what was typed before it.
#[test]
fn a_flush_seals_what_was_typed_while_the_one_before_it_waited() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let (hung, note) = (Uuid::new_v4(), Uuid::new_v4());
    make(hung, CounterContent::CONTENT_TYPE);
    make(note, TextContent::CONTENT_TYPE);
    open(hung, CounterContent::CONTENT_TYPE);
    open(note, TextContent::CONTENT_TYPE);
    type_text(note, 0, "apples");
    add(hung, 1);
    wait_for_count(hung, 1);
    flush();
    let rests = |shared: &Shared| {
        let sent = shared.pending() == 0 && shared.waiting == 0 && !shared.draining;
        (sent && shared.parked.is_some()).then_some(())
    };
    crate::wait_until("the first edits are sent", rests);

    crate::types::hang(true);
    let flushing = || {
        let (done, answered) = std::sync::mpsc::channel();
        send_flush(move |_| {
            let _ = done.send(());
        });
        answered
    };
    let first = flushing();
    crate::wait_until("the flush waits for the counter", |shared| {
        (shared.pending() == 0 && shared.parked.is_some()).then_some(())
    });
    harness.relay().hold_requests(true);
    type_text(note, 0, "pears and ");
    crate::wait_until("the device keeps what was typed", |shared| {
        (shared.unsealed > 0 && shared.undurable == 0).then_some(())
    });
    let second = flushing();
    crate::wait_until("the worker took the second flush", |shared| {
        (shared.pending() == 0 && shared.parked.is_some()).then_some(())
    });
    harness.relay().hold_requests(false);
    crate::wait_until("the server ordered what was typed", |shared| {
        (shared.owing > 0 || shared.unsealed == 0).then_some(())
    });
    crate::types::hang(false);
    for flushed in [first, second] {
        crate::wait_for_answer(&flushed, FLUSH_TIMEOUT).expect("the flush is answered");
    }
    crate::wait_until("what was typed is sealed and sent", |shared| {
        (shared.unsealed == 0).then(|| rests(shared)).flatten()
    });
}
