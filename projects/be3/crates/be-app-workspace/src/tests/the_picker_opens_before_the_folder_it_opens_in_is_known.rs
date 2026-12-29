use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
use be_type_workspace::FolderContent;

use super::*;

/// What was shown lately waits for nothing. The folder of the document shown, and what may be made
/// there, join it once the host says what that is, and what is in it once it is listed.
#[test]
fn the_picker_opens_before_the_folder_it_opens_in_is_known() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let folder = Uuid::from_u128(0x0b48);
    let mut going = filter();
    going.recent = Some(vec![places.budget]);
    going.place = Some(BlockParent::Block(folder));
    let children = BlockQuery::Children(folder);
    for asked in [BlockQuery::Block(folder), children] {
        fixture.test.store().leave_listing(asked);
    }
    let host = Host::default();
    host.set_editable(true);
    let request = be_sdk_beui::OpenPicker {
        filter: going,
        parent: BlockParent::Unfiled,
        sheet: None,
    };
    let picker = BeuiTest::<PickerRoot>::picker_beside(&fixture.test, host.clone(), request);
    let mut fixture = Fixture::new(picker.with_size(Vec2::new(520.0, 560.0)), host);
    fixture.settle();
    assert!(
        fixture
            .test
            .shown(&format!("picker.recent.{}", places.budget))
    );
    assert!(!fixture.test.shown("picker.folder") && !fixture.test.shown("picker.new"));

    let mut info = BlockInfo::new(folder, FolderContent::CONTENT_TYPE, BlockParent::Root);
    info.set_name("Drafts");
    fixture
        .host
        .set_blocks(BlockQuery::Block(folder), vec![info]);
    fixture.settle();
    assert!(fixture.says("Drafts") && fixture.says("New in Drafts"));
    assert!(
        fixture.says("Loading\u{2026}") && !fixture.says("Nothing here yet"),
        "what is in it is not known yet"
    );
    fixture.host.fail_blocks(children, "Offline".to_owned());
    fixture.settle();
    assert!(fixture.says("What is in this folder can't be read."));
    fixture.host.set_blocks(children, Vec::new());
    fixture.settle();
    assert!(fixture.says("Nothing here yet"));
}
