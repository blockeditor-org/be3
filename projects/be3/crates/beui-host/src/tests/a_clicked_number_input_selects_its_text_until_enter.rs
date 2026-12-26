use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_clicked_number_input_selects_its_text_until_enter() {
    let _root = crate::reactive::RootScope::new();
    let changes = create_signal(Vec::new());
    let (document, [input]) = toolbar_of(move || {
        [view! {
            <NumberInput
                value={Binding::new(1234.0, move |next| changes.update(|changes| changes.push(next)))}
            />
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let middle = harness.center(input);

    harness.click(middle);
    harness.frame(Vec::new());
    let field = harness.find("number.field");

    let opened = harness
        .document()
        .api::<unstyled::TextInputApi>(field)
        .selection();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0], 0..4);

    let left = pos2(harness.rect(field).left() + 12.0, middle.y);
    harness.drag(left, left + Vec2::new(18.0, 0.0));
    harness.frame(Vec::new());

    assert!(
        changes.with_untracked(|changes| changes.is_empty()),
        "dragging inside the field must not change the value"
    );
    let selection = harness
        .document()
        .api::<unstyled::TextInputApi>(field)
        .selection();
    assert!(
        selection.len() == 1 && !selection[0].is_empty() && selection[0] != (0..4),
        "dragging inside the field selects part of its text, not {selection:?}"
    );
    harness.find("number.field");

    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());

    assert!(
        harness.document().find_test_id("number.field").is_none(),
        "enter closes the field"
    );
}
