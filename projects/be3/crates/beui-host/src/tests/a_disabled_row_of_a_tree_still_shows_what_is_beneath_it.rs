use super::*;

#[test]
fn a_disabled_row_of_a_tree_still_shows_what_is_beneath_it() {
    let _root = crate::reactive::RootScope::new();
    let expanded = create_signal(false);
    let document = build_node(move || {
        view! {
            <Collection
                item={move |key: usize| CollectionItem {
                    label: format!("row {key}"),
                    disabled: key == 0,
                    expandable: key == 0,
                    expanded: expanded.get(),
                    ..CollectionItem::default()
                }}
            >||
                <CollectionTree
                    depth={|_| 0}
                    keys={vec![0usize]}
                    entry_test_id={|key: usize| format!("row.{key}")}
                    on_expand={move |(_, open): (usize, bool)| expanded.set(open)}
                >|row: CollectionEntryHandle<usize>|
                    <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                </CollectionTree>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let chevron = harness.center(harness.find("row.0.chevron"));
    harness.click(chevron);
    harness.settle();
    assert!(expanded.get_untracked());
    assert!(harness.document().input().focused().is_none());
}
