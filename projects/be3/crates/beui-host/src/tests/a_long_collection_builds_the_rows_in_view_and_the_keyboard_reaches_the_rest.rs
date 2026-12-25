use super::*;
use crate::reactive::*;

#[test]
fn a_long_collection_builds_the_rows_in_view_and_the_keyboard_reaches_the_rest() {
    let _root = crate::reactive::RootScope::new();
    let mut lists = LongCollections::new([200, 0]);
    assert!(lists.built(150).is_none(), "a row out of view is not built");

    let first = lists.at(0);
    lists.harness.click(first);
    lists.harness.key(Key::End, Modifiers::NONE);
    lists.harness.settle();
    let column = lists.harness.rect(lists.harness.find("column.0"));
    let last = lists.built(199).expect("End goes to the last row");
    assert!(
        column.expand(0.5).contains_rect(last),
        "which is scrolled into view, {last:?} in {column:?}"
    );
    for key in [Key::PageUp, Key::PageDown, Key::Home] {
        lists.harness.key(key, Modifiers::NONE);
        lists.harness.settle();
    }
    assert_eq!(
        lists.at(0),
        first,
        "the row has the focus, whose keys go on"
    );

    // Rows built as the list scrolls under a carry are places for it as those it began over.
    let (from, onto) = (lists.at(1), lists.at(6));
    lists.harness.down(from, PointerButton::Primary);
    lists.harness.hover(from + Vec2::new(0.0, 12.0));
    lists.harness.hover(onto);
    lists.harness.settle();
    lists
        .harness
        .scroll_at(onto, Vec2::new(0.0, -2600.0), Modifiers::NONE);
    lists.harness.settle();
    let under = (50..200)
        .find(|row| lists.built(*row).is_some_and(|rect| rect.contains(onto)))
        .expect("a row far down the list is under the pointer");
    let beside = lists.built(under).expect("it is built").max.y - 2.0;
    let beside = Pos2::new(onto.x, beside);
    lists.harness.hover(beside);
    lists.harness.up(beside, PointerButton::Primary);
    lists.harness.settle();
    let [(1, 0, Some(after))] = lists.drops.get_untracked()[..] else {
        panic!("dropped once, among the rows: {:?}", lists.drops);
    };
    assert!(
        after.abs_diff(under) <= 1,
        "it lands beside the row under the pointer, {under}, not after {after}"
    );
}
