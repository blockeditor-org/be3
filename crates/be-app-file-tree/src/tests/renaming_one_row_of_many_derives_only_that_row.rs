use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
use be_type_workspace::FolderContent;

use super::*;
use crate::root::rows::DERIVED;

/// The rows of My files, the eighth named `renamed`.
fn rows(count: u128, renamed: &str) -> Vec<BlockInfo> {
    (0..count)
        .map(|index| {
            let mut info = BlockInfo::new(
                Uuid::from_u128(100 + index),
                FolderContent::CONTENT_TYPE,
                BlockParent::Block(MY_FILES),
            );
            info.set_intrinsic_name(match index {
                7 => renamed.to_owned(),
                _ => format!("Row {index}"),
            });
            info
        })
        .collect()
}

/// How many rows are derived for a row renamed among `count`, as a title typed into a text
/// renames its row on every keystroke, and whether the renamed row shows its new name.
fn derived_for_rename_among(count: u128) -> usize {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    my_files(&mut fixture, rows(count, "Notes"));
    fixture.settle();
    let before = DERIVED.with(std::cell::Cell::get);
    fixture
        .host
        .set_blocks(BlockQuery::References(MY_FILES), rows(count, "Notes!"));
    fixture.settle();
    let derived = DERIVED.with(std::cell::Cell::get) - before;
    {
        let document = fixture.test.document();
        let root = document.root().expect("the files pane has a root");
        assert!(
            says_within(&document, root, "Notes!"),
            "the renamed row shows its new name"
        );
    }
    // Typing into the text grows it too: a change to its sizes alone derives no row.
    let before = DERIVED.with(std::cell::Cell::get);
    let mut grown = rows(count, "Notes!");
    grown[7].size = 100;
    grown[7].tree_size = 100;
    fixture
        .host
        .set_blocks(BlockQuery::References(MY_FILES), grown);
    fixture.settle();
    assert_eq!(
        DERIVED.with(std::cell::Cell::get) - before,
        1,
        "only the grown row's sizes are set again"
    );
    // And My files, which holds it, grows with it: its own row's sizes are set again, and none
    // of the rows inside, whose inspection names it only by its name.
    let before = DERIVED.with(std::cell::Cell::get);
    let mut files = files_workspace(&fixture.host, &rows(count, "Notes!"));
    files.tree_size = 100;
    fixture.host.set_blocks(BlockQuery::Roots, vec![files]);
    fixture.settle();
    assert_eq!(
        DERIVED.with(std::cell::Cell::get) - before,
        1,
        "only My files' own row's sizes are set again"
    );
    derived
}

#[test]
fn renaming_one_row_of_many_derives_only_that_row() {
    let few = derived_for_rename_among(50);
    let many = derived_for_rename_among(500);
    assert_eq!(
        few, many,
        "rows derived for a rename do not grow with the rows around it"
    );
    assert!(few <= 2, "rows derived for one rename: {few}");
}
