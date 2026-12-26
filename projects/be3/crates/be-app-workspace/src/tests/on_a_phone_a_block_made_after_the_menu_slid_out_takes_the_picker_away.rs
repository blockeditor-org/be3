use be_sdk_beui::{BlockLocation, CreationProgress, DialogAnswer};

use super::*;

/// A block is often made only after the menu it was picked in is gone: what placed the picker is
/// still told that it is done with.
#[test]
fn on_a_phone_a_block_made_after_the_menu_slid_out_takes_the_picker_away() {
    let (mut fixture, _) = editor_sized(Some(Vec2::new(390.0, 844.0)));
    fixture.test.catalog(catalog());
    let mut fixture = picking_with(&fixture, filter(), BlockLocation::Root, Some(0));
    fixture.test.settle();
    fixture
        .test
        .click(format!("picker.menu.{TEMPLATE_EDITOR}/main"));
    fixture.test.settle();
    assert!(!fixture.test.shown("sheet.handle"), "the menu slid out");
    assert!(
        fixture.test.take_dialog_closes().is_empty() && fixture.test.take_picked().is_empty(),
        "and the picker stays for the block being made"
    );

    let created = Uuid::new_v4();
    report_creation(
        &mut fixture,
        CreationProgress::Created(created.into_bytes()),
    );
    fixture.test.settle();
    assert_eq!(fixture.test.take_picked().len(), 1);
    assert_eq!(
        fixture.test.take_dialog_closes(),
        [DialogAnswer::Dismissed],
        "with no sheet left to slide out, it goes at once"
    );
}
