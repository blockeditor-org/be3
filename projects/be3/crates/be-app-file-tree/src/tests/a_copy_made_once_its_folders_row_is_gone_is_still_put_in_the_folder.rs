use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockCommand, BlockParent, BlockQuery};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn a_copy_made_once_its_folders_row_is_gone_is_still_put_in_the_folder() {
    let page_of = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let mut house = named_block(3, FolderContent::CONTENT_TYPE, page_of.id, "House");
    let inside = named_block(5, PLAIN, house.id, "Plan");
    house.references = vec![inside.id];
    let mut fixture = page(page_of.clone(), vec![house.clone()]);
    expand(&mut fixture, &house, vec![inside.clone()]);
    fixture.settle();
    fixture.asked();
    let beside = across(fixture.row(inside.id), 0.2);
    let source = Uuid::from_u128(8);
    assert!(fixture.arrive_from(source, None, beside, false, DropAction::Copy));
    fixture.arrive_from(source, None, beside, true, DropAction::Copy);
    let replies = fixture.test.take_requests_where(|call| match call {
        HostCall::CopyBlocks { reply, .. } => Ok(reply),
        other => Err(other),
    });
    let [reply]: [_; 1] = replies.try_into().ok().expect("one copy is asked for");
    let note = named_block(7, PLAIN, page_of.id, "Note");
    let references = BlockQuery::References(page_of.id);
    fixture.host.set_blocks(references, vec![note]);
    fixture.settle();
    let copy = Uuid::from_u128(9);
    fixture.test.answer(reply, copied(copy));
    fixture.settle();
    assert_eq!(
        fixture.asked(),
        [(
            copy,
            BlockCommand::Place {
                change: Uuid::nil(),
                block_type: PLAIN,
                parent: BlockParent::Block(house.id),
                linked: false,
            }
        )]
    );
}
