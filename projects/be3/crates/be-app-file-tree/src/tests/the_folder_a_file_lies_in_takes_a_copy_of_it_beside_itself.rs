use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockCommand, BlockParent};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn the_folder_a_file_lies_in_takes_a_copy_of_it_beside_itself() {
    let folder = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let first = named_block(5, PLAIN, folder.id, "First");
    let second = named_block(6, PLAIN, folder.id, "Second");
    let mut fixture = page(folder.clone(), vec![first.clone(), second.clone()]);
    fixture.asked();
    let from = Some(ListedIn {
        container: folder.id,
        linked: false,
    });
    let beside = across(fixture.row(first.id), 0.8);
    assert!(
        !fixture.arrive_from(first.id, from, beside, false, DropAction::Move),
        "it lies there already"
    );
    assert!(fixture.arrive_from(first.id, from, beside, false, DropAction::Copy));
    fixture.arrive_from(first.id, from, beside, true, DropAction::Copy);
    let replies = fixture.test.take_requests_where(|call| match call {
        HostCall::CopyBlocks { reply, parent, .. } => Ok((reply, parent)),
        other => Err(other),
    });
    let [(reply, parent)]: [_; 1] = replies.try_into().ok().expect("one copy is asked for");
    assert_eq!(parent, BlockParent::Block(folder.id));
    let copy = Uuid::from_u128(9);
    fixture.test.answer(reply, copied(copy));
    fixture.settle();
    assert_eq!(
        fixture.asked(),
        [
            (
                copy,
                BlockCommand::Place {
                    change: Uuid::nil(),
                    block_type: PLAIN,
                    parent: BlockParent::Block(folder.id),
                    linked: false,
                }
            ),
            (
                copy,
                BlockCommand::Reorder {
                    change: Uuid::nil(),
                    parent: folder.id,
                    from: Some(second.id),
                    after: Some(first.id),
                }
            )
        ]
    );
}
