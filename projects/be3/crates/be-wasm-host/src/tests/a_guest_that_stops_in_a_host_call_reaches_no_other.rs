use super::*;

/// The step's error, of a guest that sends a frame straight after `call`: the frame must not go,
/// whichever way the call stops the guest.
fn stopped(call: &str, realloc: &str) -> String {
    let source = reallocating_guest(
        &format!("{call} (call $host_send (i32.const 1024) (i32.const 4))"),
        realloc,
    );
    let mut app = host().load_bytes(source.as_bytes()).unwrap();
    app.start().unwrap();
    let failure = app.step().unwrap_err();
    assert!(
        app.take_outbound().is_empty(),
        "it ran on past {call}: {failure}"
    );
    failure
}

#[test]
fn a_guest_that_stops_in_a_host_call_reaches_no_other() {
    // A trap in the call itself, a fast one that cannot throw.
    let failure = stopped(
        "(drop (call $ask_adapter (i32.const 16000000) (i32.const 4)))",
        "unreachable",
    );
    assert!(failure.contains("run past the guest's memory"), "{failure}");

    // The answer's list is written into the guest, which its cabi_realloc finds room for.
    let poll = "(call $poll (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 2048))";
    let failure = stopped(poll, "unreachable");
    assert!(failure.contains("unreachable"), "{failure}");

    let failure = stopped(
        poll,
        "(call $host_send (i32.const 1024) (i32.const 4)) (i32.const 4096)",
    );
    assert!(failure.contains("from cabi_realloc"), "{failure}");

    let failure = stopped(poll, "(i32.const 16000000)");
    assert!(failure.contains("run past the guest's memory"), "{failure}");
}
