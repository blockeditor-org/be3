use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockFilter, BlockInfo, BlockParent, ChildContent};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn new_of_one_kind_makes_it_with_nothing_to_choose() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let trips = Uuid::new_v4();
    let place = BlockParent::Block(trips);
    let info = BlockInfo::new(trips, FolderContent::CONTENT_TYPE, BlockParent::Root);
    fixture.test.store().add_block(info);
    let only = |kind| BlockFilter {
        block_types: vec![kind],
        ..making_in(place)
    };

    let folder = only(FolderContent::CONTENT_TYPE);
    let mut folder = picking(&fixture, folder, BlockParent::Detached);
    folder.settle();
    let made = folder.test.store().created();
    assert_eq!(made.len(), 1, "one folder is made, not {made:?}");
    let picked = folder.test.take_picked();
    let picked = picked.into_iter().map(|picked| picked.unwrap().unwrap());
    assert_eq!(picked.map(|it| it.block_id).collect::<Vec<_>>(), made);

    let mut note = picking(&fixture, only(TEMPLATE_TYPE), BlockParent::Detached);
    note.settle();
    note.settle();
    let begun = note.test.children().iter().any(|placement| {
        placement.content
            == ChildContent::Creation {
                editor: TEMPLATE_EDITOR,
                template: "main".to_owned(),
            }
    });
    assert!(begun, "its editor is asked to make it");
    assert_eq!(note.test.take_child_commits().len(), 1);
}
