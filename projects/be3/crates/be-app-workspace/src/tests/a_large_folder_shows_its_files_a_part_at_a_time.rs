use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn a_large_folder_shows_its_files_a_part_at_a_time() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let folder = Uuid::from_u128(0x0b49);
    let within = BlockParent::Block(folder);
    let mut info = BlockInfo::new(folder, FolderContent::CONTENT_TYPE, BlockParent::Root);
    info.set_name("Archive");
    let files: Vec<BlockInfo> = (0..300)
        .map(|at| {
            let mut file = BlockInfo::new(Uuid::from_u128(0x0c00 + at), SHOWN_TYPE, within);
            file.set_name(format!("File {at}"));
            file
        })
        .collect();
    info.references = files.iter().map(|file| file.id).collect();
    let mut going = filter();
    going.recent = Some(Vec::new());
    going.place = Some(within);
    let mut fixture = picking(&fixture, going, BlockParent::Unfiled);
    fixture
        .host
        .set_blocks(BlockQuery::Block(folder), vec![info]);
    fixture
        .host
        .set_blocks(BlockQuery::Children(folder), files);
    fixture.settle();
    assert!(fixture.says("File 29") && !fixture.says("File 30"));
    assert!(fixture.says("270 more\u{2026}"));
    fixture.test.click("picker.folder.more");
    fixture.settle();
    assert!(fixture.says("File 229") && fixture.says("70 more\u{2026}"));
    fixture.test.click("picker.folder.more");
    fixture.settle();
    assert!(fixture.says("File 299") && !fixture.test.shown("picker.folder.more"));
}
