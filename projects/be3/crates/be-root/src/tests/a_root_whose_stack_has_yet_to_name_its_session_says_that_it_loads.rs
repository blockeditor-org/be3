use super::*;
use be_wasm_root_api::Shows;

use crate::{MENU_LAYER, SESSION_NOTICE_LAYER, SESSION_NOTICE_SURFACE};

/// Until the block stack says what to show, a slow phone's screen is not left plain: a bar moves
/// in the middle after a moment, and its menu's button only once something must be wrong. A press
/// goes through to what lies under it.
#[test]
fn a_root_whose_stack_has_yet_to_name_its_session_says_that_it_loads() {
    // Its module is read until the test ends.
    let (hold, held) = std::sync::mpsc::channel::<()>();
    let held = Arc::new(std::sync::Mutex::new(held));
    let mut root = embedding_beside(move |path: &str| {
        shipped_with_stack(path, || {
            let _ = held.lock().map(|held| held.recv());
            Err("the test ended".to_owned())
        })
    });
    let mut time = 1;
    let first = step(&mut root, time);
    assert!(
        shown(&first)
            .iter()
            .all(|layer| *layer == crate::ROOT_LAYER)
    );
    assert_eq!(first.shows, Shows::Nothing);
    time += 1_000_000_000;
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "the session's notice shows",
        |done| layer_of(done, SESSION_NOTICE_LAYER).is_some(),
    );
    let painting = painting_of(&mut root, &mut time, SESSION_NOTICE_SURFACE);
    beui_paint_snapshot::assert_painting(
        "a_root_whose_stack_has_yet_to_name_its_session_says_that_it_loads",
        painting,
    );
    time += 1;
    let done = step(&mut root, time);
    assert_eq!(
        done.shows,
        Shows::Loading,
        "its host hears that it shows nothing else yet"
    );
    assert!(layer_of(&done, MENU_LAYER).is_none());
    let layer = layer_of(&done, SESSION_NOTICE_LAYER).expect("it still shows");
    assert!(!layer.takes(be_lib_geometry::pos2(10.0, 10.0)));
    time = NO_SESSION;
    let done = step(&mut root, time);
    assert!(layer_of(&done, MENU_LAYER).is_some());
    assert_eq!(
        done.shows,
        Shows::Stuck,
        "its menu beside the bar is not what it opened"
    );
    drop(hold);
}
