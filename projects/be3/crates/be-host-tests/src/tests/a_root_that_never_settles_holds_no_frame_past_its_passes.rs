use be_wasm_root_testing::UNSETTLED_PASSES;

use super::*;

/// The root that shows what a host owes any root (projects/be3/crates/be-wasm-root-testing).
const ROOT: &str = be_wasm_root_testing::ENTRY;

/// How many passes a frame has at most, one more in the frame something opens in: what led up to
/// that counts for none.
const PASSES: u32 = 9;

/// A frame an editor opens in goes on until what follows is in (be3:root's
/// `frame-done.unsettled`). A root that says so in every pass, and asks its host something in
/// each, holds a frame for the passes it has at most, and the next one goes on from there.
#[test]
fn a_root_that_never_settles_holds_no_frame_past_its_passes() {
    let mut host = HostTest::root(ROOT, Options::default());
    host.run(&["step", "on"]);
    host.run(&["settle"]);
    let (frames, passes) = frames_for(&mut host, |host| {
        host.key("F12");
    });
    assert!(
        passes >= UNSETTLED_PASSES && passes <= frames * PASSES,
        "{passes} passes in {frames} frames"
    );
    host.close();
}
