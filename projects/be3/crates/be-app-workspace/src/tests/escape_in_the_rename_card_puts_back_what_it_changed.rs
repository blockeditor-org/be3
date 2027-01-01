use be_sdk_beui::DialogAnswer;
use be_sdk_beui::be_block_content::metadata::{ICON, ICON_COLOR};
use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

/// An empty name is none of its own: the block keeps the one it had.
#[test]
fn escape_in_the_rename_card_puts_back_what_it_changed() {
    let (workspace, notes) = editor();
    let mut info = be_sdk_beui::BlockInfo::new(notes, SHOWN_TYPE, BlockParent::Root);
    info.set_name("Notes");
    info.metadata.insert(&ICON, &"star".to_owned());
    workspace.test.store().add_block(info);
    let mut fixture = renaming(&workspace, notes, None);
    fixture.settle();
    let name =
        |fixture: &mut Fixture<RenameRoot>| fixture.test.store().block(notes).unwrap().name();

    fixture.test.type_text("J");
    fixture.settle();
    assert_eq!(name(&mut fixture).as_deref(), Some("J"));
    fixture.test.key(Key::Backspace, Modifiers::NONE);
    fixture.settle();
    assert_eq!(name(&mut fixture).as_deref(), Some("Notes"));

    fixture.test.type_text("Journal");
    fixture.test.click("rename.color.pink");
    fixture.test.click("rename.icon.default");
    fixture.settle();
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();
    assert_eq!(fixture.test.take_dialog_closes(), [DialogAnswer::Dismissed]);
    let info = fixture.test.store().block(notes).unwrap();
    assert_eq!(info.name().as_deref(), Some("Notes"));
    assert_eq!(info.metadata.get(&ICON).as_deref(), Some("star"));
    assert_eq!(info.metadata.get(&ICON_COLOR), None);
}
