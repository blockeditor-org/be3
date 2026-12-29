use be_sdk_beui::{BlockParent, CreationProgress};

use super::*;

#[test]
fn a_failed_creation_is_shown_and_dismissing_it_brings_the_list_back() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let mut fixture = picking(&fixture, filter(), BlockParent::Root);
    fixture.settle();
    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.settle();
    fixture.settle();

    report_creation(
        &mut fixture,
        CreationProgress::Failed("the disk is full".to_owned()),
    );
    assert!(fixture.says("the disk is full"));
    fixture.test.snapshot("a_failed_creation");
    assert!(fixture.test.take_picked().is_empty());

    fixture.click_text("Dismiss");

    assert!(fixture.test.shown("picker.new"));
    assert!(fixture.test.take_picked().is_empty());
}
