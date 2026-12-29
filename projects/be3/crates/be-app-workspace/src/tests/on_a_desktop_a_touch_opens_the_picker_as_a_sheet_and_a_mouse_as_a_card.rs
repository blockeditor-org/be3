use be_sdk_beui::BlockParent;
use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

#[test]
fn on_a_desktop_a_touch_opens_the_picker_as_a_sheet_and_a_mouse_as_a_card() {
    let (mut workspace, _) = editor();
    workspace.test.catalog(catalog());

    let mut fixture = picking(&workspace, filter(), BlockParent::Root);
    fixture.test.settle();
    assert!(fixture.test.shown("picker.search"));
    assert!(
        !fixture.test.shown("sheet.handle"),
        "a pick a mouse asked for opens the picker as a card"
    );
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.test.settle();
    assert!(!fixture.test.shown("picker.search"));
    assert_eq!(
        fixture.test.take_picked(),
        vec![Ok(None)],
        "escaping the picker cancels the pick"
    );

    let mut fixture = picking_with(&workspace, filter(), BlockParent::Root, Some(0));
    fixture.test.settle();
    assert!(
        fixture.test.shown("sheet.handle") && fixture.test.shown("picker.search"),
        "a pick a finger asked for opens the picker as a sheet, on a desktop too"
    );
    fixture
        .test
        .snapshot("on_a_desktop_a_touch_opens_the_picker_as_a_sheet");
}
