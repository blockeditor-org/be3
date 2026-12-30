use be_sdk_beui::{BlockParent, CreationProgress, DialogAnswer};

use be_sdk_beui::beui::styled::LOADING_GRACE;

use super::*;

/// With the list gone before, what lies beneath it would show for a frame or two and then the block.
#[test]
fn on_a_phone_the_list_stays_until_the_block_it_makes_is_there() {
    let (mut fixture, _) = editor_sized(Some(Vec2::new(390.0, 844.0)));
    fixture.test.catalog(catalog());
    let mut fixture = picking_with(&fixture, filter(), BlockParent::Root, Some(0));
    fixture.test.settle();
    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.test.run();
    assert!(!fixture.says("Making"), "what comes at once says nothing");
    fixture.test.advance(LOADING_GRACE);
    fixture.test.settle();
    assert!(fixture.says("Making\u{2026}"));
    fixture
        .test
        .snapshot("on_a_phone_the_row_of_a_block_being_made_says_so");
    fixture.test.click("picker.new.import");
    fixture.test.settle();
    assert!(
        fixture.test.shown("sheet.handle") && !fixture.says("Importing"),
        "the list stays and takes no other press"
    );
    assert!(fixture.test.take_dialog_closes().is_empty() && fixture.test.take_picked().is_empty());

    report_creation(&mut fixture, CreationProgress::Created(Uuid::new_v4()));
    assert_eq!(
        fixture.test.take_picked().len(),
        1,
        "it answers as the list begins to slide out"
    );
    fixture.test.settle();
    assert!(!fixture.test.shown("sheet.handle"));
    assert_eq!(
        fixture.test.take_dialog_closes(),
        [DialogAnswer::Dismissed],
        "and goes once that is out of sight"
    );
}
