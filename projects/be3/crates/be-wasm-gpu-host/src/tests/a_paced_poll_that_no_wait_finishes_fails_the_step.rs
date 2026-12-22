use super::*;

/// A completion a paced gpu waits for and never sees finish is an error of the app's step
/// (`Gpu::take_error`), not a line in its log: it would otherwise land in whichever later step
/// it happened to finish by, which rounds rule out. The queue finishes all it is asked for, so
/// the promise here is one the device was never told of.
#[test]
fn a_paced_poll_that_no_wait_finishes_fails_the_step() {
    let mut gpu = gpu();
    gpu.pace();
    gpu.web
        .work
        .insert(u64::MAX, be_wasm_ops::local::Promise::new(5));
    assert!(gpu.settle_web(false).is_empty());
    let failure = gpu.take_error().expect("the step fails");
    assert!(failure.contains("did not finish"), "{failure}");
    assert!(gpu.take_logged().is_empty());
}
