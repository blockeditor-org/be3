use super::*;

/// Frames take the stack's updates, and the worker hands one over after the last frame took and
/// before a test's wait reads the handover: the wait takes it and returns, for the test's own
/// pass to act on (a graph change wakes the host, and posts no letter), without asking `done`
/// and waiting for an update past it, which a quiet stack never sends (`take_updates_or_wait`).
#[test]
fn a_wait_returns_for_an_update_it_took_itself() {
    let harness = Harness::start();
    harness.connect();
    take_updates_in_frame();
    let handover = with_stack(|stack| Arc::clone(&stack.handover)).expect("the stack is running");
    handover.put(
        Arc::default(),
        seen::Moved::Shown,
        seen::Told::default(),
        true,
    );

    let asked = std::cell::Cell::new(0);
    take_updates_or_wait("an update past the one put", || {
        asked.set(asked.get() + 1);
        false
    });
    assert_eq!(
        asked.get(),
        0,
        "the wait returned with the update it took, before asking whether the caller was done"
    );
}
