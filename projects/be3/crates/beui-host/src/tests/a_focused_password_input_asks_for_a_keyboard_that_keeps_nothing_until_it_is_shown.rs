use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_focused_password_input_asks_for_a_keyboard_that_keeps_nothing_until_it_is_shown() {
    let _root = crate::reactive::RootScope::new();
    let kind = create_signal(InputKind::Password);
    let document = build_node(move || {
        view! {
            <TextInput value="" kind={kind} />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.click(pos2(100.0, 16.0));
    let mut masked = move || {
        let area = harness.frame(Vec::new()).main().window.requests.ime.clone();
        area.expect("the focused field takes text").masked
    };
    assert!(masked());

    // As a button beside it does that shows the password.
    kind.set(InputKind::Text);
    assert!(!masked());
}
