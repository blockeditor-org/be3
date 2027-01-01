use super::*;
use crate::primitives::{Frame, Text};
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_carry_past_the_last_row_of_a_tree_opens_its_gap_beneath_what_that_holds() {
    let _root = RootScope::new();
    let dropped = create_signal(None::<RowDrop<usize>>);
    let document = build_node(move || {
        view! {
            <Frame height=300.0>
                <Collection
                    item={|key: usize| CollectionItem {
                        label: format!("row {key}"),
                        expandable: key == 0,
                        expanded: key == 0,
                        ..CollectionItem::default()
                    }}
                    drag={|keys: Vec<usize>| Some(crate::drag::Carry::new(keys[0]))}
                    drops={vec![RowDrops::new(
                        |_: &usize| |drop: &RowDrop<usize>| matches!(drop, RowDrop::Among { parent: None, .. }),
                        move |_: usize, drop| dropped.set(Some(drop)),
                    )]}
                >||
                    <CollectionTree
                        keys={create_signal(vec![0usize, 1, 2])}
                        depth={|key: usize| key.min(1)}
                        entry_test_id={|key: usize| format!("tree.{key}")}
                    >|_: CollectionEntryHandle<usize>|
                        <Text>"row"</Text>
                    </CollectionTree>
                </Collection>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let rows = |harness: &Harness| {
        [0, 1, 2].map(|key| harness.rect(harness.find(&format!("tree.{key}.row"))))
    };
    let resting = rows(&harness);
    let from = resting[1].center();
    // Just past the last row, where rows read as further apart than they are would still be.
    let at = Pos2::new(from.x, resting[2].bottom()) + Vec2::new(0.0, 6.0);
    harness.down(from, PointerButton::Primary);
    harness.hover(from + Vec2::new(0.0, 10.0));
    harness.hover(at);
    harness.settle();
    assert_eq!(rows(&harness), resting, "the gap is past them all");
    harness.up(at, PointerButton::Primary);
    assert_eq!(
        dropped.get_untracked(),
        Some(RowDrop::Among {
            parent: None,
            after: Some(0)
        })
    );
}
