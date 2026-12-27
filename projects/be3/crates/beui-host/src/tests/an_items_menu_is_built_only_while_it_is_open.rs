use super::*;
use crate::reactive::*;
use crate::styled::{Collection, CollectionEntryHandle, CollectionList, ItemMenu, Text};
use crate::unstyled::CollectionItem;

#[test]
fn an_items_menu_is_built_only_while_it_is_open() {
    let _root = crate::reactive::RootScope::new();
    let built = create_signal(Vec::<usize>::new());
    let document = build_node(move || {
        view! {
            <Collection
                item={|row: usize| CollectionItem {
                    label: format!("Row {row}"),
                    ..CollectionItem::default()
                }}
                menu={move |row: usize| Some(ItemMenu::new(move || {
                    built.update(|built| built.push(row));
                    view! {
                        <unstyled::MenuItem label="Rename" @test_id={"menu.rename".to_owned()} />
                        <unstyled::MenuItem label="Delete" />
                    }
                }))}
            >||
                <CollectionList
                    keys={(0usize..3).collect::<Vec<_>>()}
                    entry_test_id={|row: usize| format!("row.{row}")}
                >|row: CollectionEntryHandle<usize>|
                    <Text>{create_memo(move || format!("Row {}", row.key.get()))}</Text>
                </CollectionList>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    assert_eq!(built.get_untracked(), Vec::<usize>::new());
    harness.click(harness.center(harness.find("row.1")));
    for times in 1..=2 {
        harness.key(Key::ContextMenu, Modifiers::NONE);
        harness.settle();
        assert_eq!(
            built.get_untracked(),
            vec![1; times],
            "the menu opened alone"
        );
        assert!(harness.document().find_test_id("menu.rename").is_some());
        harness.key(Key::Escape, Modifiers::NONE);
        harness.settle();
        assert!(harness.document().find_test_id("menu.rename").is_none());
    }
}
