use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent};
use be_type_chat::ChatContent;
use be_type_workspace::WorkspaceContent;

use super::*;

/// The picker's rows carry what the account has not read in each block (`BlockInfo::unread`)
/// as a badge, with the block's name bold, as the files do.
#[test]
fn the_pickers_rows_show_what_is_unread_in_each_block() {
    let (mut fixture, _) = editor();
    let mut types = catalog();
    let mut chat = types.types[2].clone();
    chat.block_type = ChatContent::CONTENT_TYPE;
    chat.display_name = "Chat".to_owned();
    types.types.push(chat);
    fixture.test.catalog(types);
    let space = Uuid::new_v4();
    let lunch = unread_chat(&mut fixture, BlockParent::Block(space), "Lunch", 2);
    let notes = Uuid::new_v4();
    let mut team = BlockInfo::new(space, WorkspaceContent::CONTENT_TYPE, BlockParent::Root);
    team.set_name("Team space");
    team.references = vec![lunch, notes];
    fixture.test.store().add_block(team);
    let mut read = BlockInfo::new(notes, SHOWN_TYPE, BlockParent::Block(space));
    read.set_intrinsic_name("Notes".to_owned());
    fixture.test.store().add_block(read);

    let going = going_from(BlockParent::Block(space), vec![lunch, notes]);
    let mut fixture = picking(&fixture, going, BlockParent::Unfiled);
    fixture.settle();

    assert!(
        fixture.test.shown(&format!("picker.blocks.{lunch}.unread")),
        "the unread block's row carries a badge"
    );
    assert!(
        !fixture.test.shown(&format!("picker.blocks.{notes}.unread")),
        "a block with nothing unread carries none"
    );
    fixture
        .test
        .snapshot("the_pickers_rows_show_what_is_unread_in_each_block");
}
