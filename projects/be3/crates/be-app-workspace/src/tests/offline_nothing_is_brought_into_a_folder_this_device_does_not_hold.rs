use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};

use super::*;

/// What is imported goes into a folder by a change of it, as what is made does, so both say why
/// they can't and leave the list as it was.
#[test]
fn offline_nothing_is_brought_into_a_folder_this_device_does_not_hold() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let folder = Uuid::new_v4();
    let mut info = BlockInfo::new(folder, FolderContent::CONTENT_TYPE, BlockParent::Root);
    info.set_name("Away");
    info.out_of_reach = true;
    fixture
        .test
        .store()
        .leave_listing(BlockQuery::Block(folder));
    let mut placing = filter();
    placing.place = Some(BlockParent::Block(folder));
    let mut fixture = picking(&fixture, placing, BlockParent::Block(folder));
    fixture
        .host
        .set_blocks(BlockQuery::Block(folder), vec![info]);
    fixture.settle();
    for row in [
        "picker.new.import".to_owned(),
        format!("picker.new.{TEMPLATE_EDITOR}/main"),
    ] {
        fixture.test.click(&row);
        fixture.settle();
        assert!(fixture.says("Can't add here while offline"), "{row}");
        fixture.click_text("Dismiss");
        assert!(fixture.test.shown(&row), "the list is there again");
    }
}
