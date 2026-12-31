use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::List;
use crate::styled::*;

/// Leaving a collection and coming back, or showing it in another arrangement, finds the item that
/// was selected; the open one is what Tab comes to while nothing shown is selected.
#[test]
fn tab_comes_back_to_the_selected_item_of_a_collection_not_the_open_one() {
    let _root = crate::reactive::RootScope::new();
    let keys = create_signal(vec![0usize, 1, 2]);
    let listed = create_signal(false);
    let focused = create_signal(None::<usize>);
    let document = build_node(move || {
        view! {
            <List spacing=Space::None>
                <Button label="Before" />
                <Collection
                    item={|key: usize| CollectionItem {
                        label: format!("row {key}"),
                        ..CollectionItem::default()
                    }}
                    current={Some(1)}
                >||
                    <Dynamic value={listed}>|listed: bool| {
                        match listed {
                            false => view! {
                                <CollectionTree
                                    depth={|_| 0}
                                    keys={keys}
                                    entry_test_id={|key: usize| format!("tree.{key}")}
                                >|row: CollectionEntryHandle<usize>|
                                    <Watched row focused={focused} />
                                </CollectionTree>
                            },
                            true => view! {
                                <CollectionGrid
                                    keys={keys}
                                    size=TileSize::Small
                                    leading={|_| Children::default()}
                                >|row: CollectionEntryHandle<usize>|
                                    <Watched row focused={focused} />
                                </CollectionGrid>
                            },
                        }
                    }</Dynamic>
                </Collection>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let tab = |harness: &mut Harness| {
        harness.key(Key::Tab, Modifiers::NONE);
        harness.frame(Vec::new());
    };
    let leave = |harness: &mut Harness| {
        harness.key(Key::Tab, Modifiers::SHIFT);
        harness.frame(Vec::new());
        assert_eq!(focused.get_untracked(), None);
    };
    tab(&mut harness);
    tab(&mut harness);
    assert_eq!(focused.get_untracked(), Some(1), "what is open is selected");

    let row = harness.center(harness.find("tree.2.row"));
    harness.click(row);
    harness.frame(Vec::new());
    leave(&mut harness);
    tab(&mut harness);
    assert_eq!(focused.get_untracked(), Some(2), "the row clicked");

    leave(&mut harness);
    listed.set(true);
    harness.frame(Vec::new());
    tab(&mut harness);
    assert_eq!(
        focused.get_untracked(),
        Some(2),
        "another arrangement keeps it"
    );

    leave(&mut harness);
    keys.set(vec![0, 1]);
    harness.frame(Vec::new());
    tab(&mut harness);
    assert_eq!(
        focused.get_untracked(),
        Some(1),
        "the open item, with nothing selected shown"
    );
}

/// A row that says in `focused` whether the keyboard is on it.
#[component]
fn Watched(row: CollectionEntryHandle<usize>, focused: Signal<Option<usize>>) -> NodeId {
    let CollectionEntryHandle {
        key, focused: here, ..
    } = row;
    create_effect(move || match here.get() {
        true => focused.set(Some(key.get())),
        false => focused.update(|focused| {
            focused.take_if(|focused| *focused == key.get());
        }),
    });
    view! {
        <Text>{create_memo(move || format!("row {}", key.get()))}</Text>
    }
}
