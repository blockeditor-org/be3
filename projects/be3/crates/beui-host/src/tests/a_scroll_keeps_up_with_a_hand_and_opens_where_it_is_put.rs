use super::*;
use crate::native::with_reactive_scope;
use crate::reactive::*;
use crate::{PreferenceLayer, PreferenceSource};
use std::time::Duration;

#[test]
fn a_scroll_keeps_up_with_a_hand_and_opens_where_it_is_put() {
    let _root = RootScope::new();
    let api = ComponentRef::new();
    let mut harness = a_scroll_to_go_about_in(api);
    let shown = |harness: &mut Harness| {
        let shown = pictures(&harness.frame(Vec::new()));
        harness.pause(Duration::from_millis(300));
        shown
    };
    let page = |repeat| {
        Input::Key(beui::Keystroke {
            key: Some(Key::PageDown),
            pressed: true,
            repeat,
            ..Default::default()
        })
    };

    harness.key(Key::Tab, Modifiers::NONE);
    harness.pause(Duration::from_millis(300));
    assert_eq!(pictures(&harness.frame(vec![page(false)])), 1);
    harness.pause(Duration::from_millis(300));
    assert_eq!(
        pictures(&harness.frame(vec![page(true)])),
        0,
        "a key held that repeats is not to lag behind"
    );
    harness.key(Key::PageUp, Modifiers::NONE);
    harness.pause(Duration::from_millis(300));

    let at = harness.center(harness.document().root().expect("a root"));
    harness.scroll_at(at, vec2(0.0, -50.0), Modifiers::NONE);
    assert_eq!(shown(&mut harness), 0, "a wheel scrolls");
    with_reactive_scope(harness.document_mut(), || api.get().put_at(0.0));
    assert_eq!(shown(&mut harness), 0, "it is put there");

    harness.context().preferences().set_layer(
        PreferenceSource::System,
        PreferenceLayer {
            motion: Some(Motion::Instant),
            ..PreferenceLayer::EMPTY
        },
    );
    harness.frame(Vec::new());
    with_reactive_scope(harness.document_mut(), || {
        api.get().scroll_to(10.0 * GLIDE_ROW)
    });
    assert_eq!(shown(&mut harness), 0, "without motion nothing moves");
}
