use super::*;
use crate::reactive::*;

/// Revealed in the update that makes the window too small to show it, as when a keyboard opens, a
/// row built is shown, and so is one revealed once it was let go.
#[test]
fn a_row_revealed_as_its_list_shrinks_past_it_is_shown() {
    let _root = crate::reactive::RootScope::new();
    for let_go in [false, true] {
        let collection = ComponentRef::<CollectionApi<usize>>::new();
        let document = build_node(move || {
            view! {
                <Collection
                    api={collection}
                    item={|key: usize| CollectionItem {
                        label: format!("row {key}"),
                        ..CollectionItem::default()
                    }}
                >||
                    <CollectionTree
                        depth={|_| 0}
                        keys={indices(40)}
                        entry_test_id={|key: usize| format!("row.{key}")}
                    >|row: CollectionEntryHandle<usize>|
                        <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                    </CollectionTree>
                </Collection>
            }
        });
        let mut harness = Harness::sized(document, vec2(200.0, 300.0));
        harness.settle();
        let height = harness.rect(harness.find("row.9.row")).bottom();
        harness.resize(vec2(200.0, height - 90.0));
        if let_go {
            harness.settle();
            let row = harness.document().find_test_id("row.9.row");
            assert_eq!(row.and_then(|row| harness.document().node_rect(row)), None);
        }
        with_installed(harness.document_mut(), || {
            collection.get().reveal(&9);
        });
        harness.settle();
        let rect = harness.rect(harness.find("row.9.row"));
        assert!(
            rect.top() >= -0.01 && rect.bottom() <= height - 89.99,
            "the row is at {rect:?}"
        );
    }
}
