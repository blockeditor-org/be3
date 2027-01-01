use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, PickedBlock};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn a_new_block_whose_row_shows_before_the_picker_gives_the_keyboard_back_is_named() {
    let folder = Uuid::from_u128(2);
    let mut projects = BlockInfo::new(
        folder,
        FolderContent::CONTENT_TYPE,
        BlockParent::Block(MY_FILES),
    );
    projects.set_intrinsic_name("Projects".to_owned());
    let mut fixture = page(projects, Vec::new());

    fixture.new();
    // The picker, a view of another app's, has it.
    fixture.test.blur();
    fixture.settle();
    let made = Uuid::from_u128(11);
    fixture.test.answer_picker(Ok(Some(PickedBlock {
        block_id: made,
        block_type: FolderContent::CONTENT_TYPE,
        linked: false,
        name: None,
        placed: None,
        at: None,
    })));
    let mut untitled = BlockInfo::new(
        made,
        FolderContent::CONTENT_TYPE,
        BlockParent::Block(folder),
    );
    untitled.set_intrinsic_name("Untitled".to_owned());
    fixture
        .host
        .set_blocks(BlockQuery::References(folder), vec![untitled]);
    fixture.settle();
    assert!(fixture.test.shown(&format!("file-tree.{made}.row")));

    fixture.test.focus();
    fixture.settle();
    assert!(
        fixture.test.shown(&format!("file-tree.{made}.rename")),
        "its name is asked for once the keyboard is back"
    );
    fixture.test.type_text("Plans");
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert!(!fixture.test.shown(&format!("file-tree.{made}.rename")));
    assert!(
        fixture.test.take_offers().is_empty(),
        "its first name is not told"
    );
}
