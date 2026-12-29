use std::time::Duration;

use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
use be_type_workspace::FolderContent;

use super::*;

/// The folder is listed a frame after the picker is asked for: it shows once that is here, rather
/// than saying for a frame that it loads.
#[test]
fn the_picker_shows_first_with_what_is_in_its_folder() {
    let (mut beside, _) = editor();
    beside.test.catalog(catalog());
    let folder = Uuid::from_u128(0x0b49);
    let children = BlockQuery::Children(folder);
    beside.test.store().leave_listing(children);
    let mut info = BlockInfo::new(folder, FolderContent::CONTENT_TYPE, BlockParent::Root);
    info.set_name("Drafts");
    let host = Host::default();
    host.set_editable(true);
    host.set_blocks(BlockQuery::Block(folder), vec![info]);
    let within = BlockParent::Block(folder);
    let mut placing = filter();
    placing.place = Some(within);
    let request = be_sdk_beui::OpenPicker {
        filter: placing,
        parent: within,
        sheet: None,
    };
    let test = BeuiTest::<PickerRoot>::picker_beside(&beside.test, host.clone(), request);
    let mut fixture = Fixture::new(test.with_size(Vec2::new(520.0, 560.0)), host);
    fixture.test.run();
    assert!(!fixture.says("Drafts") && !fixture.says("Loading\u{2026}"));
    fixture.host.set_blocks(children, Vec::new());
    fixture.test.advance(Duration::ZERO);
    fixture.test.run();
    assert!(fixture.says("Drafts") && fixture.says("Nothing here yet"));
}
