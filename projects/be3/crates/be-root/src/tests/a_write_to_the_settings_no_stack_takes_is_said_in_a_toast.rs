use be_wasm_stack_api::{SettingsKind, SettingsLayer, SettingsWrite};

use super::*;
use crate::TOAST_LAYER;

#[test]
fn a_write_to_the_settings_no_stack_takes_is_said_in_a_toast() {
    // The host wrote settings while the root reaches no stack's instance: they are refused, not
    // lost in silence.
    let mut root = embedding();
    let mut time = 1;
    let first = step(&mut root, time);
    assert!(layer_of(&first, TOAST_LAYER).is_none(), "nothing to say");
    root.write_settings(
        SettingsKind::Display,
        vec![SettingsWrite {
            layer: SettingsLayer::ThisDevice,
            base: Vec::new(),
            wanted: Vec::new(),
        }],
    );
    let _ = until(
        &mut root,
        &mut time,
        Vec::new(),
        "the root says the settings were not saved",
        |done| layer_of(done, TOAST_LAYER).is_some(),
    );
}
