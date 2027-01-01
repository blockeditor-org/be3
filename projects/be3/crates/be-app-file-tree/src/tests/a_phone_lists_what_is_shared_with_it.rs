use be_sdk_beui::be_block_content::VIEW_TYPE;
use be_sdk_beui::{AccessLevel, BlockQuery};

use super::*;

#[test]
fn a_phone_lists_what_is_shared_with_it() {
    let mut given = named_block(5, PLAIN, Uuid::from_u128(6), "Plan");
    let plan = given.id;
    given.author = Some(Uuid::from_u128(9));
    given.access = AccessLevel::View;
    let row = format!("file-tree.{plan}.row");

    let mut home = phone();
    my_files(&mut home, Vec::new());
    home.host.set_blocks(BlockQuery::Shared, vec![given.clone()]);
    home.settle();
    assert!(!home.test.shown(&row));
    assert!(home.says("1 item"), "Home says how many there are");

    let mut fixture = section_page(SHARED, VIEW_TYPE, true);
    fixture.host.set_blocks(BlockQuery::Shared, vec![given]);
    fixture.settle();
    fixture
        .test
        .snapshot("a_phone_lists_what_is_shared_with_it");
    assert!(
        !fixture.test.shown("file-tree.new"),
        "nothing is made there"
    );
    fixture.test.click(row);
    fixture.settle();
    assert_eq!(
        fixture.opened(),
        vec![plan],
        "tapping a shared file opens it"
    );
}
