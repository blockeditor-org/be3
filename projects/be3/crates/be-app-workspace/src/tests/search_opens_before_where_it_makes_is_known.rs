use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, SearchResults};

use super::*;

/// What was shown lately waits for nothing. What may be made joins what is found once the host says
/// what the document shown lies in, and a guest, with no files of their own, is offered none.
#[test]
fn search_opens_before_where_it_makes_is_known() {
    let (mut beside, _) = editor();
    beside.test.catalog(catalog());
    let places = places(&mut beside);
    let folder = Uuid::from_u128(0x0b48);
    let asked = BlockQuery::Block(folder);
    beside.test.store().leave_listing(asked);
    let searching = |from: BlockParent| {
        let going = going_from(from, vec![places.budget]);
        let mut fixture = picking(&beside, going, BlockParent::Unfiled);
        fixture.settle();
        assert!(
            fixture
                .test
                .shown(&format!("picker.blocks.{}", places.budget))
        );
        let none = SearchResults {
            searched: true,
            ..SearchResults::default()
        };
        fixture.host.set_search(typing("zoo"), none);
        fixture.test.type_text("zoo");
        fixture.settle();
        assert!(!fixture.test.shown("picker.create"));
        assert!(fixture.says("No file is named so or says so."));
        fixture
    };
    let mut fixture = searching(BlockParent::Block(folder));
    let mut info = BlockInfo::new(folder, FolderContent::CONTENT_TYPE, BlockParent::Root);
    info.set_name("Drafts");
    fixture.host.set_blocks(asked, vec![info]);
    fixture.settle();
    assert!(fixture.test.shown("picker.create") && fixture.says("in Drafts"));

    searching(BlockParent::Unfiled);
}
