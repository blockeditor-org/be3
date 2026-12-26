use super::*;
use crate::reactive::*;
use crate::styled::{Collection, CollectionEntryHandle, CollectionList, Text};
use crate::unstyled::CollectionItem;

#[test]
fn a_list_row_whose_leading_shows_nothing_leaves_no_room_for_it() {
    let _root = crate::reactive::RootScope::new();
    let pictured = create_signal(true);
    let document = build_node(move || {
        view! {
            <Collection item={|_: usize| CollectionItem::default()}>||
                <CollectionList
                    keys={vec![0usize]}
                    entry_test_id={|row: usize| format!("row.{row}")}
                    leading={move |_: CollectionEntryHandle<usize>| {
                        let shown = view! {
                            <Show value={pictured}>
                                <Text>"\u{2022}"</Text>
                            </Show>
                        };
                        Children::from(shown)
                    }}
                >|_: CollectionEntryHandle<usize>|
                    <Text @test_id="label">"Row"</Text>
                </CollectionList>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let left = |harness: &Harness| harness.rect(harness.find("label")).left();
    let beside = left(&harness);
    pictured.set(false);
    harness.settle();
    let alone = left(&harness);
    assert!(alone < beside, "{alone} is left of {beside}");
}
