use super::*;

/// A call the root lets go of is answered all the same, which steps it once more for nothing: in
/// each of its frames, when one waits for no app.
#[test]
fn a_frame_with_no_app_to_wait_for_asks_the_host_nothing() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Resource {
            instance: Rc::new(()),
            on_drop: Box::new(|| Box::pin(async {})),
        }
    }));
    executor.enter(|| be_wasm_ops::guest::spawn(super::super::frame(Duration::ZERO)));
    let mut sent = Vec::new();
    executor
        .step(Vec::new(), &mut sent)
        .expect("a step with nothing to take in");
    assert!(sent.is_empty(), "{} frames were sent", sent.len());
}
