use super::*;

/// be-wasm-guest-webgpu checks every answer it is given, among them handles, limits, mapped
/// bytes, lists, errors raised in a scope and tickets that settle later, and panics at one it did
/// not expect. Replayed, it is given them all from its recording.
#[test]
fn a_guest_that_calls_every_shape_of_the_gpu_replays_without_one() {
    let module = include_bytes!(env!("GUEST_WEBGPU_WASM"));
    let run = Run::new("a_guest_that_calls_every_shape_of_the_gpu_replays_without_one");
    let mut app = recorded(module, &run);
    app.start().unwrap();
    app.step().unwrap();
    let done = app.take_outbound();
    assert_eq!(done, vec![b"\0done".to_vec()]);
    app.stop();

    let steps = steps(&mut replay(run.recording(), module));
    assert_eq!(steps.len(), 3);
    assert!(steps.iter().all(|step| step.end == End::Returned));
    assert_eq!(steps[1].sent, done);
    assert!(steps[1].called.len() > 100, "{}", steps[1].called.len());
}
