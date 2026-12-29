use be_sdk_beui::DialogAnswer;

use super::*;

#[test]
fn back_closes_the_rename_card() {
    let (workspace, block) = editor();
    let mut fixture = renaming(&workspace, block, None);
    assert!(fixture.says("Rename"));
    fixture.test.back();
    fixture.settle();
    assert_eq!(fixture.test.take_dialog_closes(), [DialogAnswer::Dismissed]);
}
