use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, PickedBlock};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn a_new_block_s_rename_is_dropped_once_a_press_in_the_files_brings_the_keyboard_back() {
    let folder = Uuid::from_u128(2);
    let mut projects = BlockInfo::new(
        folder,
        FolderContent::CONTENT_TYPE,
        BlockParent::Block(MY_FILES),
    );
    projects.set_intrinsic_name("Projects".to_owned());
    let mut fixture = page(projects, Vec::new());

    fixture.new();
    // The picker, a view of another app's, has it, then a document the person pressed.
    fixture.test.blur();
    fixture.settle();
    let made = Uuid::from_u128(11);
    fixture.test.answer_picker(Ok(Some(PickedBlock {
        block_id: made,
        block_type: Uuid::from_u128(7),
        linked: false,
        name: None,
        placed: None,
        at: None,
    })));
    let mut untitled = BlockInfo::new(made, Uuid::from_u128(7), BlockParent::Block(folder));
    untitled.set_intrinsic_name("Untitled".to_owned());
    fixture
        .host
        .set_blocks(BlockQuery::References(folder), vec![untitled]);
    fixture.settle();
    assert!(fixture.test.shown(&format!("file-tree.{made}.row")));

    let pos = (fixture.test.rect_of(&format!("file-tree.{made}.row"))).center();
    let button = |pressed| Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
    };
    let press = vec![Input::PointerMoved(pos), Input::Focus(true), button(true)];
    fixture.test.step(press);
    fixture.test.step(vec![button(false)]);
    fixture.settle();
    assert!(
        !fixture.test.shown(&format!("file-tree.{made}.rename")),
        "the person moved on, so its name is asked for no more"
    );
}
