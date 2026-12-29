use be_sdk_beui::{BlockParent, CreationProgress, DialogAnswer};

use super::*;

#[test]
fn back_asks_a_creation_dialog_to_dismiss_itself_first() {
    let (mut fixture, _) = editor();
    let mut dialog = catalog();
    dialog.templates[0].dialog = true;
    fixture.test.catalog(dialog);
    let mut fixture = picking(&fixture, filter(), BlockParent::Root);
    fixture.settle();
    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.settle();
    fixture.settle();
    report_creation_answer(&mut fixture, CreationProgress::Options, None);

    fixture.test.back();
    fixture.test.settle();
    assert_eq!(
        fixture.test.take_child_dismissals().len(),
        1,
        "back goes to the creation dialog rather than closing it"
    );
    assert!(fixture.test.shown("picker.creation"));
    assert!(fixture.test.take_picked().is_empty());

    report_creation_answer(
        &mut fixture,
        CreationProgress::Options,
        Some(DialogAnswer::Dismissed),
    );
    assert!(!fixture.test.shown("picker.creation"));
    assert!(
        fixture.test.shown("picker.new") && fixture.test.take_picked().is_empty(),
        "the list it was asked from is there again"
    );
    fixture.test.back();
    fixture.test.settle();
    assert_eq!(fixture.test.take_picked(), vec![Ok(None)]);
}
