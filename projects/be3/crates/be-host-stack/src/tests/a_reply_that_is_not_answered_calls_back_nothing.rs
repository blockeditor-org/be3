use super::*;
use crate::replies::expect;

/// A reply that is dropped, as one that still waits for a silent server is when the stack stops,
/// calls back nothing and lets go of what it held, which whoever waits hears. With no stack it is refused at once, as its command is
/// dropped.
#[test]
fn a_reply_that_is_not_answered_calls_back_nothing() {
    let harness = Harness::relayed();
    harness.connect();
    let (heard, hearing) = std::sync::mpsc::channel();
    drop(expect(move |answer: Result<(), String>| {
        let _ = heard.send(answer);
    }));
    assert!(hearing.recv().is_err(), "one dropped is not answered");

    harness.relay().hold_answers(true);
    let listed = list_members();
    crate::crash();
    assert!(
        runtime().block_on(listed).is_err(),
        "who waits for one the stack stops before is told"
    );

    let (heard, hearing) = std::sync::mpsc::channel();
    drop(expect(move |answer: Result<(), String>| {
        let _ = heard.send(answer);
    }));
    assert_eq!(
        hearing.recv(),
        Ok(Err(crate::replies::NO_STACK.to_owned())),
        "with no stack it is refused at once"
    );
}
