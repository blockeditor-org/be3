use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

/// The rows a tree of `rows` builds to be shown, and then to have its last row walked to.
fn built_of(rows: usize) -> [usize; 2] {
    let built = StoredCell::new(0usize);
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("row {key}"),
                    ..CollectionItem::default()
                }}
            >||
                <CollectionTree
                    depth={|_| 0}
                    keys={(0..rows).collect::<Vec<_>>()}
                    entry_test_id={|key: usize| format!("row.{key}")}
                >|row: CollectionEntryHandle<usize>| {
                    built.set(built.get() + 1);
                    view! {
                        <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                    }
                }</CollectionTree>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let shown = built.get();
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::End, Modifiers::NONE);
    harness.settle();
    let last = harness.find(&format!("row.{}.row", rows - 1));
    let rect = harness.rect(last);
    assert!(
        rect.top() >= 0.0 && rect.bottom() <= VIEWPORT.y,
        "End shows the last row, which is at {rect:?}"
    );
    [shown, built.get()]
}

#[test]
fn a_tree_builds_only_the_rows_in_view_however_many_it_has() {
    let _root = crate::reactive::RootScope::new();
    let (few, many) = (built_of(200), built_of(5_000));
    assert_eq!(few, many, "rows built, and once the last is shown");
    assert!(few[1] < 150, "{few:?} rows built");
}
