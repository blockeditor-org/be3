use be_sdk::{Input, Key, TimedInput};

use super::*;

/// K makes a triangle's window take the clipboard's keys itself, as a terminal's does, from its
/// next frame on: what a root's page test of Ctrl+V needs.
#[test]
fn a_triangle_told_k_takes_the_clipboard_keys() {
    let host = EditorHost::default();
    let module = Module::default();
    host.join_module(&module);
    let mut triangle = Triangle::new(host.clone());
    triangle.open_view(View::MAIN);
    let mut handler = module
        .take_handler()
        .expect("the triangle handles the region it was asked to open");
    let shown = region();
    assert!(!handler.frame(&[shown.clone()])[0].window.clipboard_keys);

    let mut k = Input::Key(Default::default());
    if let Input::Key(stroke) = &mut k {
        stroke.key = Some(Key::K);
        stroke.pressed = true;
    }
    handler.input(&shown, &TimedInput::from(k), None);
    for _ in 0..2 {
        assert!(
            handler.frame(&[shown.clone()])[0].window.clipboard_keys,
            "its window takes the clipboard's keys from the frame after K on"
        );
    }
}
