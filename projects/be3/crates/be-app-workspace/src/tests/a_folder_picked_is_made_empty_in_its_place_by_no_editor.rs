use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockLocation, PickedBlock};
use be_type_workspace::FolderContent;

use super::*;

/// A folder has no editor: the picker makes it itself, empty, in the folder it is asked for, and
/// answers at once with no creation shown.
#[test]
fn a_folder_picked_is_made_empty_in_its_place_by_no_editor() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let trips = Uuid::new_v4();
    let info = BlockInfo::new(trips, FolderContent::CONTENT_TYPE, BlockParent::Root);
    fixture.test.store().add_block(info);
    let mut placing = filter();
    placing.place = Some(BlockLocation::Block(trips.into_bytes()));
    let mut fixture = picking(&fixture, placing, BlockLocation::Detached);
    fixture.settle();

    fixture
        .test
        .click(format!("picker.menu.{}/folder", Uuid::nil()));
    fixture.settle();

    assert!(!fixture.test.shown("picker.creation"), "no editor makes it");
    let made = fixture.test.store().created();
    let [made] = made.as_slice() else {
        panic!("one block is made, not {made:?}");
    };
    let info = fixture
        .test
        .store()
        .block(*made)
        .expect("the folder is stored");
    assert_eq!(info.block_type, FolderContent::CONTENT_TYPE);
    assert_eq!(
        info.parent,
        Some(BlockParent::Block(trips)),
        "it is made in the folder it is asked for"
    );
    assert_eq!(
        fixture.test.take_picked(),
        vec![Ok(Some(PickedBlock {
            block_id: made.into_bytes(),
            block_type: FolderContent::CONTENT_TYPE.into_bytes(),
            linked: false,
            named: false,
            placed: true,
        }))],
        "the pick is answered with it, to be named where it shows"
    );
}
