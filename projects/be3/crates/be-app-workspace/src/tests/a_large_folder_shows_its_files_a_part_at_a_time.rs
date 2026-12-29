use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockInfo, BlockParent};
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
    let store = fixture.test.store();
    for block in files.into_iter().chain([info]) {
        store.add_block(block);
    }
    let mut fixture = picking(&fixture, going, BlockParent::Unfiled);
    fixture.settle();
    let ends_at = |fixture: &Fixture<PickerRoot>, last: u128| {
        let document = fixture.test.document();
        let has = |id: String| document.find_test_id(&id).is_some();
        let file = |at: u128| has(format!("picker.folder.{}", Uuid::from_u128(0x0c00 + at)));
        assert!(
            file(last) && !file(last + 1),
            "it shows the files to {last}"
        );
        has("picker.folder.more".to_owned())
    };
    assert!(ends_at(&fixture, 29), "and offers more");
    for (last, more) in [(229, true), (299, false)] {
        // The rows beneath it are few.
        fixture.test.key(Key::End, Modifiers::NONE);
        fixture.settle();
        while !fixture.test.shown("picker.folder.more") {
            fixture.test.key(Key::ArrowUp, Modifiers::NONE);
            fixture.settle();
        }
        fixture.test.click("picker.folder.more");
        fixture.settle();
        assert_eq!(ends_at(&fixture, last), more);
    }
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    let picked = fixture.test.take_picked().pop();
    let picked = picked.and_then(|picked| picked.ok().flatten());
    assert_eq!(
        picked.map(|picked| picked.block_id),
        Some(Uuid::from_u128(0x0c00 + 230)),
        "the keyboard goes on with the first that came"
    );
}
