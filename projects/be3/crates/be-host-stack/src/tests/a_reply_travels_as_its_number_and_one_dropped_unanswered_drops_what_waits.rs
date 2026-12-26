use super::*;
use crate::replies::{Reply, expect};

/// A reply crosses from the page to the worker as bytes: the copy that encoded it no longer
/// stands for the waiting, and the decoded one answers it. What still waits on a reply when the
/// stack stops is dropped without an answer, as dropping a callback would; and with no stack,
/// what would wait is answered at once with its refusal, as its command is dropped.
#[test]
fn a_reply_travels_as_its_number_and_one_dropped_unanswered_drops_what_waits() {
    let harness = Harness::start();
    harness.connect();
    let (heard, hearing) = std::sync::mpsc::channel();
    let reply = expect(move |answer: Result<u64, String>| {
        let _ = heard.send(answer);
    });
    let bytes = be_wasm_schema::encode(&reply).expect("it encodes");
    drop(reply);
    let decoded: Reply<Result<u64, String>> = be_wasm_schema::decode(&bytes).expect("it decodes");
    decoded.send(Ok(3));
    assert_eq!(hearing.recv(), Ok(Ok(3)));

    let (heard, hearing) = std::sync::mpsc::channel::<Result<(), String>>();
    let reply = expect(move |answer: Result<(), String>| {
        let _ = heard.send(answer);
    });
    let decoded: Reply<Result<(), String>> =
        be_wasm_schema::decode(&be_wasm_schema::encode(&reply).expect("it encodes"))
            .expect("decodes");
    drop(reply);
    drop(decoded);
    stop();
    assert!(
        hearing.recv().is_err(),
        "what waited is dropped without an answer"
    );

    let (heard, hearing) = std::sync::mpsc::channel::<Result<(), String>>();
    drop(expect(move |answer: Result<(), String>| {
        let _ = heard.send(answer);
    }));
    assert_eq!(
        hearing.recv(),
        Ok(Err(crate::replies::NO_STACK.to_owned())),
        "with no stack it is refused at once"
    );
}
