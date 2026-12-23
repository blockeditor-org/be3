use super::*;
use crate::reactive::*;

/// A row added above the pointer moves the rows under it, and what is held still over them is
/// dropped where they are now.
#[test]
fn a_row_arriving_above_a_carry_leaves_it_on_the_row_under_the_pointer() {
    let _root = RootScope::new();
    let keys = create_signal(vec![1usize, 2, 3, 4, 5]);
    let dropped = create_signal(None::<RowDrop<usize>>);
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("row {key}"),
                    ..CollectionItem::default()
                }}
                drag={|keys: Vec<usize>| Some(crate::drag::Carry::new(keys[0]))}
                drops={vec![RowDrops::new(
                    |_: &usize| |drop: &RowDrop<usize>| matches!(drop, RowDrop::Among { .. }),
                    move |_: usize, drop| dropped.set(Some(drop)),
                )]}
            >||
                <CollectionList keys={keys} entry_test_id={|key: usize| format!("row.{key}")} />
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let row = |harness: &Harness, key: usize| harness.rect(harness.find(&format!("row.{key}")));
    let from = row(&harness, 5).center();
    let over = row(&harness, 3);
    let at = Pos2::new(over.center().x, over.top() + over.height() * 0.75);
    harness.down(from, PointerButton::Primary);
    harness.hover(from - Vec2::new(0.0, 10.0));
    harness.hover(at);
    harness.settle();

    keys.set(vec![0, 1, 2, 3, 4, 5]);
    harness.settle();
    harness.up(at, PointerButton::Primary);
    assert_eq!(
        dropped.get_untracked(),
        Some(RowDrop::Among {
            parent: None,
            after: Some(2)
        }),
        "the pointer is over the end of row 2, which came down to where row 3 was"
    );
}
