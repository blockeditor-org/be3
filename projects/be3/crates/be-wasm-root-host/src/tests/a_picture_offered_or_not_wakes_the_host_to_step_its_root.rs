use be_lib_ui_types::Modifiers;
use be_wasm_root_testing::OFFERS_A_PICTURE;

use super::*;

/// A root that asks its host to offer a picture in the last step of its frame hears the answer
/// without anything else stepping it: its host is unsettled, and so woken as the frame ends, for
/// as long as the root has the answer to take in.
#[test]
fn a_picture_offered_or_not_wakes_the_host_to_step_its_root() {
    let mut root = root();
    step(&mut root, 1);
    press_key(&mut root, OFFERS_A_PICTURE, Modifiers::NONE);
    let mut time = 2;
    step(&mut root, time);
    while root.take_shares().is_empty() {
        assert!(
            root.apps_unsettled().is_some(),
            "the answer waits for something else to step the root, after its frame {time}"
        );
        time += 1;
        step(&mut root, time);
        assert!(time < 20, "the root never heard of its picture");
    }
}
