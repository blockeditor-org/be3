use super::*;
use crate::replies::expect;

/// A reply that is dropped, or still waits for a silent server as the stack stops, calls back
/// nothing and lets go of what it held. With no stack it is refused at once, as its command is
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
    let (heard, hearing) = std::sync::mpsc::channel();
    crate::list_members(Box::new(move |listed| {
        let _ = heard.send(listed.map(|_| ()));
    }));
    crate::crash();
    assert!(hearing.recv().is_err(), "nor is one the stack stops before");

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
