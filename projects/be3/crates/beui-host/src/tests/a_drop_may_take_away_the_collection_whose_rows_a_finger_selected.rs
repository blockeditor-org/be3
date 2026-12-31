use super::*;
use crate::NodeId;
use crate::primitives::{List, Text};
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_drop_may_take_away_the_collection_whose_rows_a_finger_selected() {
    let _root = crate::reactive::RootScope::new();
    let kept = create_signal(true);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Show value={kept}>
                    <Rows taken={move || kept.set(false)} />
                </Show>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let at = |harness: &Harness, row: usize| harness.center(harness.find(&format!("row.{row}")));
    let (from, to) = (at(&harness, 0), at(&harness, 2));
    harness.touch(TouchPhase::Start, from);
    harness.advance(crate::input::LONG_PRESS_DELAY);
    harness.frame(Vec::new());
    harness.touch(TouchPhase::Move, from + (to - from) / 2.0);
    harness.touch(TouchPhase::Move, to);
    harness.touch(TouchPhase::End, to);
    harness.settle();
    assert!(!kept.get_untracked(), "it was dropped");
    assert!(harness.document().find_test_id("row.0").is_none());
}

#[component]
fn Rows(taken: Callback<()>) -> NodeId {
    let selected = create_signal(Vec::<usize>::new());
    view! {
        <Collection
            item={|key: usize| CollectionItem {
                label: format!("row {key}"),
                ..CollectionItem::default()
            }}
            selected={create_memo(move || selected.get())}
            on_select={selected}
            drag={|keys: Vec<usize>| Some(crate::drag::Carry::new(keys))}
            drops={vec![RowDrops::new(
                |_: &Vec<usize>| |_: &RowDrop<usize>| true,
                move |_: Vec<usize>, _: RowDrop<usize>| taken.call(()),
            )]}
        >||
            <CollectionList
                keys={vec![0usize, 1, 2, 3]}
                entry_test_id={|key: usize| format!("row.{key}")}
            >|row: CollectionEntryHandle<usize>|
                <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
            </CollectionList>
        </Collection>
    }
}
