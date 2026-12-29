use be_sdk_beui::{BlockParent, ChildStatus, CreationProgress, DialogAnswer};

use super::*;

/// Picks a type whose creation then goes as `fail` reports it, once the list has slid out.
fn fails_as(fail: impl Fn(&mut ChildStatus)) {
    let (mut fixture, _) = editor_sized(Some(Vec2::new(390.0, 844.0)));
    fixture.test.catalog(catalog());
    let mut fixture = picking_with(&fixture, filter(), BlockParent::Root, Some(0));
    fixture.test.settle();
    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.test.settle();

    fixture.test.report_children(|_, status| fail(status));
    fixture.test.settle();
    assert!(fixture.says("the disk is full"));
    assert!(fixture.test.take_dialog_closes().is_empty());

    fixture.click_text("Dismiss");
    fixture.test.settle();
    assert!(fixture.test.shown("picker.new"));
    assert!(fixture.test.take_picked().is_empty());
    fixture.test.back();
    fixture.test.settle();
    assert_eq!(fixture.test.take_picked(), [Ok(None)]);
    assert_eq!(fixture.test.take_dialog_closes(), [DialogAnswer::Dismissed]);
}

#[test]
fn on_a_phone_dismissing_a_failed_creation_brings_the_list_back() {
    fails_as(|status| {
        status.creation = Some(CreationProgress::Failed("the disk is full".to_owned()));
    });
    // Its app stopped, and says nothing more of what it was making.
    fails_as(|status| status.error = Some("the disk is full".to_owned()));
}
