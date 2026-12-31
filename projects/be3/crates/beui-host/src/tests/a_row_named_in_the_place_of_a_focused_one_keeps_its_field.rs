use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::CollectionItem;

/// A row that comes in the place of the focused one (a folder made where "Nothing here yet" had
/// the keyboard) and is named there keeps the keyboard in its field: named with it, as it shows,
/// or once it has shown.
#[test]
fn a_row_named_in_the_place_of_a_focused_one_keeps_its_field() {
    for named_when in ["with it", "as it shows", "later"] {
        let _root = crate::reactive::RootScope::new();
        let rows = create_signal(vec![0usize]);
        let editing = create_signal(None::<usize>);
        let named = create_signal(None::<String>);
        let document = build_node(move || {
            if named_when == "as it shows" {
                create_effect(move || {
                    if rows.with(|rows| rows.contains(&1)) {
                        editing.set(Some(1));
                    }
                });
            }
            view! {
                <Collection
                    item={|key: usize| CollectionItem { label: format!("row {key}"), ..CollectionItem::default() }}
                    editing
                    on_rename={move |(_, name): (usize, String)| {
                        named.set(Some(name));
                        editing.set(None);
                    }}
                    on_cancel_edit={move |_: usize| editing.set(None)}
                >||
                    <CollectionTree
                        depth={|_| 0}
                        keys={rows}
                        entry_test_id={|key: usize| format!("row.{key}")}
                    >|row: CollectionEntryHandle<usize>|
                        <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                    </CollectionTree>
                </Collection>
            }
        });
        let mut harness = Harness::new(document);
        harness.frame(Vec::new());
        let first = harness.document().find_test_id("row.0.row").expect("a row");
        harness.click(harness.center(first));
        harness.frame(Vec::new());

        rows.set(vec![1]);
        if named_when == "later" {
            harness.frame(Vec::new());
        }
        if named_when != "as it shows" {
            editing.set(Some(1));
        }
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        assert_eq!(
            editing.get_untracked(),
            Some(1),
            "{named_when}: its field stays"
        );
        harness.key(Key::Enter, Modifiers::NONE);
        harness.frame(Vec::new());
        assert_eq!(editing.get_untracked(), None, "{named_when}: and has it");
        assert_eq!(named.get_untracked(), None, "with its name as it was");
    }
}
