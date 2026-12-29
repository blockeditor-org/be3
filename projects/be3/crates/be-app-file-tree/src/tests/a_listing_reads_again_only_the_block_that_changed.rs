use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use std::cell::Cell;

use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{Root, Text};
use be_sdk_beui::{BlockInfo, BlockQuery, Editor};

use super::*;
use crate::root::rows::Listing;

const COUNT: u128 = 500;

thread_local! {
    static READ: Cell<usize> = const { Cell::new(0) };
}

/// The names of what My files lists, each counted as it is read from its block.
#[component]
fn CountedListing(editor: Editor) -> NodeId {
    let listing = Listing::watch(editor, BlockQuery::References(MY_FILES), |info| {
        READ.set(READ.get() + 1);
        info.name()
    });
    let names = create_memo(move || listing.read().unwrap_or_default().join(" "));
    view! {
        <Text>{names}</Text>
    }
}

fn rows(renamed: &str) -> Vec<BlockInfo> {
    (0..COUNT)
        .map(|index| {
            let name = match index {
                7 => renamed.to_owned(),
                _ => format!("Row {index}"),
            };
            named_block(100 + index, SHOWN, MY_FILES, &name)
        })
        .collect()
}

const SHOWN: Uuid = <FolderContent as be_sdk_beui::be_block_content::BlockContent>::CONTENT_TYPE;

#[test]
fn a_listing_reads_again_only_the_block_that_changed() {
    let host = Host::default();
    let owner = open(&host, Uuid::new_v4());
    let editor = *owner;
    let mut test = BeuiTest::<FileTreeRoot>::with_view(owner, move || {
        view! {
            <Root>
                <CountedListing editor />
            </Root>
        }
    });
    host.set_blocks(BlockQuery::References(MY_FILES), rows("Notes"));
    test.run();
    assert_eq!(READ.take(), COUNT as usize);

    host.set_blocks(BlockQuery::References(MY_FILES), rows("Letters"));
    test.run();
    assert_eq!(READ.take(), 1, "a rename reads the renamed block alone");
}
