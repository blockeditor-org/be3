use super::*;
use crate::NodeId;
use crate::primitives::{List, Text};
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::CollectionItem;

/// A finger selects two of the rows, which are then shown as tiles, filtered down to others and shown
/// again: the bar is there as long as any of them is shown. Selecting all passes a heading
/// by, ending it leaves what is selected as it is, and "Select" in the menu of a row that a finger opened starts selecting as holding it does.
#[test]
fn selecting_with_a_finger_ends_with_its_bar_and_outlives_a_change_of_arrangement() {
    let _root = crate::reactive::RootScope::new();
    let shown = create_signal(vec![0usize, 1, 2, 3]);
    let tiles = create_signal(false);
    let selected = create_signal(Vec::<usize>::new());
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("item {key}"),
                    heading: key == 0,
                    ..CollectionItem::default()
                }}
                menu={|_: usize| Some(crate::unstyled::ItemMenu::new(|| view! {
                    <MenuItem label="Rename" />
                    <MenuItem label="Delete" />
                }))}
                selected={create_memo(move || {
                    let mut selected = selected.get();
                    selected.retain(|key| shown.with(|shown| shown.contains(key)));
                    selected
                })}
                on_select={selected}
            >||
                <Arranged shown tiles />
            </Collection>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 500.0));
    let tree = harness
        .frame(Vec::new())
        .accessibility_tree("Test", Vec2::new(400.0, 500.0));
    let (button, _) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("more.2"))
        .expect("the button is described");
    harness.settle();
    let has = |harness: &Harness, named: &str| harness.document().find_test_id(named).is_some();
    let hold = |harness: &mut Harness, key: usize| {
        let at = harness.center(harness.find(&format!("item.{key}")));
        harness.touch(TouchPhase::Start, at);
        harness.advance(crate::input::LONG_PRESS_DELAY);
        harness.frame(Vec::new());
        harness.touch(TouchPhase::End, at);
        harness.settle();
    };
    let tap = |harness: &mut Harness, named: &str| {
        harness.tap(harness.center(harness.find(named)));
        harness.settle();
    };
    let state = |harness: &Harness| {
        (
            selected.get_untracked(),
            has(harness, "collection.selection.count"),
        )
    };

    let more = harness.center(harness.find("more.2"));
    harness.click(more);
    harness.settle();
    assert!(!has(&harness, "collection.select"), "a mouse has Ctrl");
    harness.key(Key::Escape, Modifiers::NONE);
    harness.settle();
    harness
        .context()
        .accessibility()
        .action(accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: *button,
            data: None,
        });
    harness.settle();
    assert!(
        has(&harness, "collection.select"),
        "a screen reader has not"
    );
    harness.key(Key::Escape, Modifiers::NONE);
    harness.settle();

    hold(&mut harness, 1);
    tap(&mut harness, "item.2");
    assert_eq!(state(&harness), (vec![1, 2], true));
    tiles.set(true);
    harness.settle();
    assert_eq!(state(&harness), (vec![1, 2], true), "shown as tiles");
    tap(&mut harness, "item.3.row");
    assert_eq!(state(&harness), (vec![1, 2, 3], true));

    shown.set(vec![0]);
    harness.settle();
    assert!(!state(&harness).1, "none of them is shown");
    shown.set(vec![0, 1, 2, 3]);
    harness.settle();
    assert!(!state(&harness).1, "nor does it go on once they are");
    selected.set(Vec::new());

    tiles.set(false);
    harness.settle();
    hold(&mut harness, 1);
    tap(&mut harness, "collection.selection.all");
    assert_eq!(state(&harness), (vec![1, 2, 3], true), "but the heading");
    tap(&mut harness, "collection.selection.done");
    assert_eq!(state(&harness), (vec![1, 2, 3], false), "still selected");
    selected.set(Vec::new());

    harness.tap(more);
    harness.settle();
    tap(&mut harness, "collection.select");
    assert_eq!(state(&harness), (vec![2], true));
    tap(&mut harness, "item.3");
    assert_eq!(state(&harness), (vec![2, 3], true));
}

#[component]
fn Arranged(shown: Signal<Vec<usize>>, tiles: Signal<bool>) -> NodeId {
    let named = |key: usize| format!("item.{key}");
    view! {
        <Dynamic value={tiles}>|tiled: bool| {
            match tiled {
                true => view! {
                    <CollectionGrid
                        keys={shown}
                        size=TileSize::Small
                        leading={|_: CollectionEntryHandle<usize>| Children::default()}
                        entry_test_id={named}
                    >|tile: CollectionEntryHandle<usize>|
                        <Text>{create_memo(move || format!("item {}", tile.key.get()))}</Text>
                    </CollectionGrid>
                },
                false => view! {
                    <CollectionList
                        keys={shown}
                        entry_test_id={named}
                    >|row: CollectionEntryHandle<usize>|
                        <List direction=Direction::Horizontal spacing=0.0>
                            <ListItem grow=1.0>
                                <Text>
                                    {create_memo(move || format!("item {}", row.key.get()))}
                                </Text>
                            </ListItem>
                            <CollectionEntryMenuButton
                                @test_id={move || format!("more.{}", row.key.get())}
                            />
                        </List>
                    </CollectionList>
                },
            }
        }</Dynamic>
    }
}
