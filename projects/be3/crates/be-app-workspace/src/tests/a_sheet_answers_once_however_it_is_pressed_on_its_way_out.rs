use be_sdk_beui::DialogAnswer;
use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

#[test]
fn a_sheet_answers_once_however_it_is_pressed_on_its_way_out() {
    let (mut workspace, block) = editor();
    workspace.settle();
    let mut fixture = renaming(&workspace, block, Some(0));
    fixture.test.settle();
    fixture.test.click("rename.name");
    fixture.test.settle();

    fixture.test.key(Key::Enter, Modifiers::NONE);
    assert!(
        fixture.test.shown("sheet.handle") && fixture.test.take_dialog_closes().is_empty(),
        "it slides out before it answers"
    );
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.test.settle();
    assert_eq!(
        fixture.test.take_dialog_closes(),
        [DialogAnswer::Accepted],
        "Escape as it goes takes nothing back"
    );
}
