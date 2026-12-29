use super::*;
use crate::reactive::*;
use crate::styled::*;

/// As a picker closes over a text, which is then beneath the pointer.
#[test]
fn a_mouse_at_rest_over_a_field_that_takes_the_focus_opens_no_keyboard() {
    for (rests, held) in [(true, true), (false, false)] {
        let _root = crate::reactive::RootScope::new();
        let focused = create_signal(false);
        let document = build_node(move || {
            view! {
                <TextInput value="" keyboard_on_focus=false focused={focused} />
            }
        });
        let mut harness = Harness::new(document);
        harness.frame(Vec::new());
        let at = pos2(20.0, 10.0);
        harness.frame(vec![match rests {
            true => Input::PointerRested(at),
            false => Input::PointerMoved(at),
        }]);
        focused.set(true);
        harness.frame(Vec::new());
        let output = harness.frame(Vec::new());
        let area = output.main().window.requests.ime.clone();
        let keyboard = area.expect("the field has the focus").keyboard;
        assert_eq!(keyboard == Keyboard::Held, held, "at rest: {rests}");
    }
}
