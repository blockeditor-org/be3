use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::CollectionItem;

/// A tree builds the rows in view alone, so the field of another is there only once it is.
#[test]
fn a_row_named_out_of_view_is_brought_there_with_its_field() {
    const LAST: usize = 999;
    let _root = crate::reactive::RootScope::new();
    let editing = create_signal(None::<usize>);
    let named = create_signal(None::<String>);
    let document = build_node(move || {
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
                    keys={(0..=LAST).collect::<Vec<_>>()}
                    entry_test_id={|key: usize| format!("row.{key}")}
                >|row: CollectionEntryHandle<usize>|
                    <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                </CollectionTree>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let row = format!("row.{LAST}.row");
    assert!(harness.document().find_test_id(&row).is_none());

    editing.set(Some(LAST));
    harness.settle();
    let rect = harness.rect(harness.find(&row));
    assert!(rect.top() >= 0.0 && rect.bottom() <= VIEWPORT.y, "{rect:?}");
    harness.frame(vec![Input::Text("Plan".to_owned())]);
    harness.key(Key::Enter, Modifiers::NONE);
    harness.settle();
    assert_eq!(named.get_untracked().as_deref(), Some("Plan"));
}
