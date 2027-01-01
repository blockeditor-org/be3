use super::*;

#[test]
fn a_tree_that_hears_of_no_expanding_stays_open() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        view! {
            <Collection
                item={move |key: usize| CollectionItem {
                    label: format!("row {key}"),
                    expandable: key == 0,
                    expanded: key == 0,
                    ..CollectionItem::default()
                }}
            >||
                <CollectionTree
                    depth={|key: usize| key}
                    keys={vec![0usize, 1]}
                    entry_test_id={|key: usize| format!("row.{key}")}
                >|row: CollectionEntryHandle<usize>|
                    <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                </CollectionTree>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    assert!(harness.document().find_test_id("row.0.chevron").is_none());
    let row = harness.center(harness.find("row.0.row"));
    harness.click(row);
    harness.key(Key::ArrowLeft, Modifiers::NONE);
    harness.settle();
    assert!(harness.document().find_test_id("row.1.row").is_some());
}
