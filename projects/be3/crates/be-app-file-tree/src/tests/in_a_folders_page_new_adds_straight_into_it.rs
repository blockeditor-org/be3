use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockQuery, ChildContent, PickedBlock};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn in_a_folders_page_new_adds_straight_into_it() {
    let projects = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let folder = projects.id;
    let road = named_block(3, PLAIN, folder, "Roadmap");
    let mut fixture = page(projects, vec![road.clone()]);
    assert!(fixture.test.shown(&format!("file-tree.{}.row", road.id)));
    assert!(
        !fixture.test.shown(&format!("file-tree.{folder}.row")),
        "the page is of what the folder holds, not of the folder"
    );
    assert!(!fixture.test.shown("file-tree.shared.row"));
    assert!(fixture.test.menu_entry("file-tree.new").enabled);
    fixture.test.snapshot("a_folders_page");

    fixture.new();
    let picker = fixture.test.placed_picker().expect("New opens the picker");
    let ChildContent::Picker { filter, .. } = picker.content else {
        unreachable!("placed_picker finds a picker")
    };
    assert_eq!(
        filter.purpose,
        be_sdk_beui::PickPurpose::New(BlockParent::Block(folder))
    );
    let made = Uuid::from_u128(11);
    fixture.test.answer_picker(Ok(Some(PickedBlock {
        block_id: made,
        block_type: PLAIN,
        linked: false,
        name: None,
        placed: None,
        at: None,
    })));
    fixture.settle();
    let untitled = named_block(11, PLAIN, folder, "Untitled");
    fixture
        .host
        .set_blocks(BlockQuery::References(folder), vec![road, untitled]);
    fixture.settle();
    assert!(
        !fixture.test.shown(&format!("file-tree.{made}.rename")),
        "it opens over the page its row is in"
    );
}
