use std::time::Duration;

use super::*;

#[test]
fn the_gap_for_a_drop_nothing_came_of_closes_again() {
    let _root = crate::reactive::RootScope::new();
    // Its rows never change for what is dropped among them.
    let mut lists = LongCollections::new([4, 4]);
    let from = lists.at(2);
    let row = lists.at(1001);
    lists.harness.down(from, PointerButton::Primary);
    lists.harness.hover(from + Vec2::new(0.0, 12.0));
    let over = Pos2::new(row.x, lists.at(1000).y - 8.0);
    lists.harness.hover(over);
    lists.harness.settle();
    let parted = lists.at(1001);
    assert!(parted.y > row.y, "the rows part for it");
    lists.harness.up(over, PointerButton::Primary);
    lists.harness.advance(Duration::from_millis(500));
    lists.harness.settle();
    assert_eq!(lists.at(1001), parted, "they wait for it to show there");
    lists.harness.advance(Duration::from_millis(500));
    lists.harness.settle();
    assert_eq!(lists.at(1001), row, "nothing came of it");
}
