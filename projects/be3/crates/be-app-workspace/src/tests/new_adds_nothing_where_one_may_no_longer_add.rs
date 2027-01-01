use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{AccessLevel, BlockInfo, BlockParent, BlockQuery, NamedBlock, Search};

use super::*;

/// Access that goes, or a folder that does, while New is open: nothing is made or linked, which would
/// be left lying elsewhere.
#[test]
fn new_adds_nothing_where_one_may_no_longer_add() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let folder = Uuid::new_v4();
    let mut info = BlockInfo::new(folder, FolderContent::CONTENT_TYPE, BlockParent::Root);
    info.set_name("Trips");
    let query = BlockQuery::Block(folder);
    fixture.test.store().leave_listing(query);
    let placing = making_in(BlockParent::Block(folder));
    let mut fixture = picking(&fixture, placing, BlockParent::Block(folder));
    let host = fixture.host.clone();
    host.set_blocks(query, vec![info.clone()]);
    fixture.settle();
    let refused = |fixture: &mut Fixture<PickerRoot>, row: &str, says: &str| {
        fixture.test.click(row);
        fixture.settle();
        assert!(fixture.says(says), "{row}: {says}");
        fixture.click_text("Dismiss");
        fixture.settle();
        assert!(fixture.test.children().is_empty() && fixture.test.take_picked().is_empty());
    };
    let note = format!("picker.new.{TEMPLATE_EDITOR}/main");
    let viewed = BlockInfo {
        access: AccessLevel::View,
        ..info.clone()
    };
    let deleted = BlockInfo {
        deleted: true,
        ..info.clone()
    };
    for (blocks, says) in [
        (vec![viewed.clone()], "You can no longer add to Trips."),
        (vec![deleted], "Trips was deleted."),
        (Vec::new(), "It was deleted, or you can no longer open it."),
    ] {
        host.set_blocks(query, blocks);
        fixture.settle();
        refused(&mut fixture, &note, says);
        refused(&mut fixture, "picker.new.import", says);
    }

    host.set_blocks(query, vec![info]);
    more_kinds(&mut fixture);
    fixture.test.click("picker.link");
    fixture.test.settle();
    let budget = Uuid::new_v4();
    let found = be_sdk_beui::SearchResults {
        names: vec![NamedBlock {
            block_id: budget,
            block_type: SHOWN_TYPE,
            name: "Budget".to_owned(),
            parent: Some(BlockParent::Unfiled),
            folders: Vec::new(),
            can_edit: true,
        }],
        searched: true,
        ..Default::default()
    };
    let elsewhere = Search {
        except: vec![folder],
        outside: Some(BlockParent::Block(folder)),
        ..typing("")
    };
    host.set_search(elsewhere, found);
    host.set_blocks(query, vec![viewed]);
    fixture.settle();
    let row = format!("picker.blocks.{budget}");
    refused(&mut fixture, &row, "You can no longer add to Trips.");
}
