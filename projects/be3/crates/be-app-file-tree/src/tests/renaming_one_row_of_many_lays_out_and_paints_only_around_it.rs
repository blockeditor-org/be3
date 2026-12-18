use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
use be_type_workspace::FolderContent;

use super::*;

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

/// The nodes measured, placed, painted and described in the frame that shows a row renamed among
/// `count`, as a title typed into a text renames its row on every keystroke.
fn renamed_among(count: u128) -> [usize; 4] {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    my_files(&mut fixture, rows(count, "Notes"));
    fixture.settle();
    fixture
        .host
        .set_blocks(BlockQuery::References(MY_FILES), rows(count, "Notes!"));
    fixture.test.step(Vec::new());
    let work = fixture.test.document().performance().latest().work;
    fixture.test.step(Vec::new());
    assert_eq!(
        fixture.test.document().performance().latest().work.measured,
        0,
        "one frame shows the rename"
    );
    [
        work.measured,
        work.placed,
        work.painted_nodes,
        work.described_nodes,
    ]
}

#[test]
fn renaming_one_row_of_many_lays_out_and_paints_only_around_it() {
    let few = renamed_among(50);
    let many = renamed_among(500);
    assert!(few[2] <= 4, "nodes painted for a rename: {few:?}");
    for (what, few, many) in ["measured", "placed", "painted", "described"]
        .into_iter()
        .zip(few)
        .zip(many)
        .map(|((what, few), many)| (what, few, many))
    {
        assert_eq!(
            few, many,
            "nodes {what} for a rename do not grow with the rows around it"
        );
    }
}
