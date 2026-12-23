use be_lib_ui_types::Modifiers;
use be_wasm_root_testing::SENDS_AS_IT_DRAWS;

use super::{a_frame_past_its_deadline_draws_without_the_child_it_waits_for::late, *};

/// A root that sends an app something in the last step of its frame hears it was sent without
/// anything else stepping it: the app here does nothing more, so but for the answer no one would
/// wake the host, which counts the root busy until it hears.
#[test]
fn a_root_that_sends_its_app_as_it_draws_wakes_the_host_to_hear_it_was_sent() {
    let mut root = root_unpaced().with_patience(PATIENT);
    step(&mut root, 1);
    press_key(&mut root, SENDS_AS_IT_DRAWS, Modifiers::NONE);
    step(&mut root, 2);
    // Not that the app has a step in flight, which never ends.
    assert_eq!(
        root.apps_unsettled(),
        Some("the root has yet to be stepped with what its apps or the host sent it"),
    );
    // Its own frame waits for no app: the one that would answer hangs.
    late(&mut root, 3, Instant::now());
    assert!(!root.take_shares().is_empty(), "the root heard it was sent");
}
