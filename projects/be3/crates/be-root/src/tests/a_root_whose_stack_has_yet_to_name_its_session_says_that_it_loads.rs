use super::*;
use crate::{SESSION_NOTICE_LAYER, SESSION_NOTICE_SURFACE};

/// Until the block stack says what to show, a slow phone's screen is not left plain: a bar moves
/// in the middle after a moment. A press goes through to what lies under it.
#[test]
fn a_root_whose_stack_has_yet_to_name_its_session_says_that_it_loads() {
    let mut root = embedding();
    let mut time = 0;
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "the session's notice shows",
        |done| layer_of(done, SESSION_NOTICE_LAYER).is_some(),
    );
    time += 1_000_000_000;
    let painting = painting_of(&mut root, &mut time, SESSION_NOTICE_SURFACE);
    beui_paint_snapshot::assert_painting(
        "a_root_whose_stack_has_yet_to_name_its_session_says_that_it_loads",
        painting,
    );
    time += 1;
    let done = step(&mut root, time);
    assert!(
        done.loading,
        "its host hears that it shows nothing else yet"
    );
    let layer = layer_of(&done, SESSION_NOTICE_LAYER).expect("it still shows");
    assert!(!layer.takes(be_lib_geometry::pos2(10.0, 10.0)));
}
