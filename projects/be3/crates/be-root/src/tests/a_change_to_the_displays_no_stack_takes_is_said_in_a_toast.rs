use be_lib_ui_types::DisplayConfig;
use be_wasm_host_types::DisplayChange;

use super::*;
use crate::TOAST_LAYER;

#[test]
fn a_change_to_the_displays_no_stack_takes_is_said_in_a_toast() {
    // The displays changed while the root reaches no stack's instance: that is not saved, which
    // it says.
    let mut root = embedding();
    let mut time = 1;
    let first = step(&mut root, time);
    assert!(layer_of(&first, TOAST_LAYER).is_none(), "nothing to say");
    root.change_displays(DisplayChange {
        from: DisplayConfig::default(),
        to: DisplayConfig::default(),
        fallen_back: Vec::new(),
    });
    let _ = until(
        &mut root,
        &mut time,
        Vec::new(),
        "the root says the settings were not saved",
        |done| layer_of(done, TOAST_LAYER).is_some(),
    );
}
