use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_highlighted_item_of_a_collection_looks_selected_and_changes_no_selection() {
    let _root = crate::reactive::RootScope::new();
    let highlighted = create_signal(None::<usize>);
    let selection = create_signal(Vec::<usize>::new());
    let looks = create_signal([false; 3]);
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("row {key}"),
                    ..CollectionItem::default()
                }}
                highlighted
                selected={create_memo(move || selection.get())}
                on_select={selection}
            >||
                <CollectionTree
                    depth={|_| 0}
                    keys={create_signal(vec![0usize, 1, 2])}
                    entry_test_id={|key: usize| format!("tree.{key}")}
                >|row: CollectionEntryHandle<usize>|
                    <Looks row looks />
                </CollectionTree>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let row = harness.center(harness.find("tree.0.row"));
    harness.click(row);
    harness.frame(Vec::new());
    harness.key(Key::ArrowDown, Modifiers::SHIFT);
    harness.frame(Vec::new());
    assert_eq!(selection.get_untracked(), [0, 1]);

    highlighted.set(Some(2));
    harness.frame(Vec::new());
    assert_eq!(selection.get_untracked(), [0, 1]);
    assert_eq!(looks.get_untracked(), [true; 3]);

    highlighted.set(None);
    harness.frame(Vec::new());
    assert_eq!(looks.get_untracked(), [true, true, false]);
    assert_eq!(selection.get_untracked(), [0, 1]);
}

/// Says in `looks` which rows look selected.
#[component]
fn Looks(row: CollectionEntryHandle<usize>, looks: Signal<[bool; 3]>) -> NodeId {
    let CollectionEntryHandle { key, selected, .. } = row;
    create_effect(move || {
        let selected = selected.get();
        looks.update(|looks| looks[key.get()] = selected);
    });
    view! {
        <Text>"row"</Text>
    }
}
