use super::*;
use crate::dock_host::unstyled::DockApi;

/// The dock stacks its tabs in the middle of a resize, which takes the window's view away.
#[test]
fn a_window_whose_modifier_resize_ends_with_its_view_keeps_the_size_it_had() {
    let _root = crate::reactive::RootScope::new();
    let SplitDock { document, dock, .. } = split_dock(Some(Modifiers::LOGO));
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    let window = floated_window(&mut harness, dock);
    let rect = |harness: &Harness| {
        let state = harness.document().api::<DockApi>(dock).state();
        state
            .window_rect(window)
            .expect("the window is still there")
    };
    let before = rect(&harness);
    let corner = harness.rect(harness.find("content.2")).max - vec2(8.0, 8.0);
    harness.frame(vec![
        Input::PointerMoved(corner),
        Input::Modifiers(Modifiers::LOGO),
    ]);
    harness.frame(vec![Input::PointerButton {
        pos: corner,
        button: PointerButton::Secondary,
        pressed: true,
    }]);
    harness.frame(vec![Input::PointerMoved(corner - vec2(60.0, 30.0))]);
    assert_ne!(
        harness.rect(harness.find("content.2")).max,
        corner + vec2(8.0, 8.0)
    );
    harness.resize(vec2(300.0, 600.0));
    harness.settle();
    assert_eq!(rect(&harness), before);
}
