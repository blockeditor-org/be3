use be_sdk_beui::{AccessLevel, BlockQuery};

use super::*;

#[test]
fn a_phone_lists_what_is_shared_with_it() {
    let mut fixture = phone();
    my_files(&mut fixture, Vec::new());
    let mut given = named_block(5, PLAIN, Uuid::from_u128(6), "Plan");
    let plan = given.id;
    given.author = Some(Uuid::from_u128(9));
    given.access = AccessLevel::View;
    fixture.host.set_blocks(BlockQuery::Shared, vec![given]);
    fixture.settle();
    let row = format!("file-tree.{plan}.row");
    assert!(fixture.test.shown(&row));

    for (pressed, shown) in [("row", false), ("chevron", true)] {
        fixture.test.click(format!("file-tree.shared.{pressed}"));
        fixture.settle();
        assert_eq!(fixture.test.shown(&row), shown, "a tap folds it in place");
    }
    assert!(fixture.test.take_opens().is_empty());
    fixture
        .test
        .snapshot("a_phone_lists_what_is_shared_with_it");

    fixture.test.click(row);
    fixture.settle();
    assert_eq!(
        fixture.opened(),
        vec![plan],
        "tapping a shared file opens it"
    );
}
