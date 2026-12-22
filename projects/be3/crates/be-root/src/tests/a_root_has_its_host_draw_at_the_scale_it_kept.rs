use be_wasm_stack_api::SessionSettings;

use super::*;

/// The scale and the height of the on-screen keyboard the person chose reach the host as numbers
/// alone, before the root reaches a stack.
#[test]
fn a_root_has_its_host_draw_at_the_scale_it_kept() {
    let kept = SessionSettings {
        scale: 150,
        keyboard_height: 60,
        ..SessionSettings::default()
    };
    let mut root = embedding().with_kept(
        be_wasm_ops::wire::encode::<be_wasm_ops::wire::Schema, _>(&kept),
    );
    hand(&mut root, &mut 1, Vec::new());
    let asked = root.take_window_scale().expect("the root asked its host");
    assert_eq!((asked.scale, asked.keyboard_share), (1.5, 0.6));
    hand(&mut root, &mut 5, Vec::new());
    assert!(root.take_window_scale().is_none(), "it asks once");
}
