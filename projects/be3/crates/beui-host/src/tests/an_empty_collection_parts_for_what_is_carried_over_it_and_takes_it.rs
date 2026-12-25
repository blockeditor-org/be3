use super::*;
use crate::reactive::*;

#[test]
fn an_empty_collection_parts_for_what_is_carried_over_it_and_takes_it() {
    let _root = crate::reactive::RootScope::new();
    let mut lists = LongCollections::new([4, 0]);
    let from = lists.at(2);
    let empty = lists.harness.rect(lists.harness.find("column.1"));

    lists.harness.down(from, PointerButton::Primary);
    lists.harness.hover(from + Vec2::new(0.0, 12.0));
    // Level with a row of the first list, which takes only what is over it.
    let over = Pos2::new(empty.center().x, from.y);
    lists.harness.hover(over);
    lists.harness.settle();
    lists.harness.up(over, PointerButton::Primary);
    lists.harness.settle();
    assert_eq!(lists.drops.get_untracked(), [(2, 1, None)]);

    lists.drops.set(Vec::new());
    let below = Pos2::new(from.x, empty.bottom() - 10.0);
    let from = lists.at(0);
    lists.harness.down(from, PointerButton::Primary);
    lists.harness.hover(from + Vec2::new(0.0, 12.0));
    lists.harness.hover(below);
    lists.harness.up(below, PointerButton::Primary);
    lists.harness.settle();
    assert_eq!(
        lists.drops.get_untracked(),
        [(0, 0, Some(3))],
        "past the last row is after it"
    );

    // The keyboard finds the empty list too, stepping from place to place.
    lists.drops.set(Vec::new());
    lists.harness.click(lists.at(0));
    let held = Modifiers {
        ctrl: true,
        shift: true,
        ..Modifiers::NONE
    };
    lists.harness.key(Key::ArrowRight, held);
    lists.harness.settle();
    assert_eq!(lists.drops.get_untracked(), [(0, 1, None)]);
}
