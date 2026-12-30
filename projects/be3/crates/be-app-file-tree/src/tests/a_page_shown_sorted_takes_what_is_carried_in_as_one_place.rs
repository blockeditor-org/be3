use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockCommand, BlockParent};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn a_page_shown_sorted_takes_what_is_carried_in_as_one_place() {
    let folder = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let first = named_block(5, PLAIN, folder.id, "First");
    let second = named_block(6, PLAIN, folder.id, "Second");
    let mut fixture = page(folder.clone(), vec![first.clone(), second.clone()]);
    fixture.test.pick_menu("file-tree.sort.name");
    fixture.settle();
    fixture.asked();
    let carried = Uuid::from_u128(9);
    let above_second = across(fixture.row(second.id), 0.2);
    let beneath = fixture.row(second.id).center() + Vec2::new(0.0, 140.0);
    let row = fixture.row(second.id);
    for at in [above_second, beneath] {
        assert!(fixture.arrive(carried, at), "the page takes it at {at:?}");
        fixture.settle();
        assert_eq!(fixture.row(second.id), row, "no gap parts the rows");
        fixture
            .test
            .snapshot("a_block_carried_in_over_a_page_shown_sorted");
        fixture.test.drag_block(at, carried, PLAIN, true);
        fixture.settle();
        let placed = BlockCommand::Place {
            change: Uuid::nil(),
            block_type: PLAIN,
            parent: BlockParent::Block(folder.id),
            linked: false,
        };
        assert_eq!(fixture.asked(), [(carried, placed)]);
    }
    assert!(
        !fixture.arrive(first.id, beneath),
        "one that is in the folder has nowhere to go in it"
    );
}
