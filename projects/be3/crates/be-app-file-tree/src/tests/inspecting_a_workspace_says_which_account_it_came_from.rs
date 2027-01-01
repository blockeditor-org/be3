use be_sdk_api::{CameFrom, CameFromWatch};
use be_sdk_beui::{AccessLevel, BlockInfo, BlockParent};

use super::*;

#[test]
fn inspecting_a_workspace_says_which_account_it_came_from() {
    let mut fixture = editor();
    let came = Uuid::from_u128(2);
    let kind = be_sdk_beui::be_block::WORKSPACE_TYPE;
    let mut listed = BlockInfo::new(came, kind, BlockParent::Root);
    listed.set_name("Garden".to_owned());
    listed.access = AccessLevel::Manage;
    let files = files_workspace(&fixture.host, &[]);
    let roots = be_sdk_beui::BlockQuery::Roots;
    fixture.host.set_blocks(roots, vec![files, listed]);
    fixture.settle();

    fixture.choose_more(came, "Inspect");
    assert!(
        !fixture.test.shown("file-tree.inspect.came-from"),
        "one made in this account came from nowhere"
    );
    fixture.test.set_watched::<CameFromWatch>(&vec![CameFrom {
        block: came,
        account: "Laptop".to_owned(),
        at: 1_772_539_200_000,
    }]);
    fixture.settle();

    assert_eq!(
        fixture.test.label("file-tree.inspect.came-from"),
        "“Laptop”, 3 March 2026"
    );
    fixture
        .test
        .snapshot("inspecting_a_workspace_says_which_account_it_came_from");
}
