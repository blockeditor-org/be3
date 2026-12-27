use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_press_on_a_tile_being_renamed_keeps_the_name_and_opens_nothing() {
    let _root = crate::reactive::RootScope::new();
    let editing = create_signal(Some(0usize));
    let opened = create_signal(0);
    let renamed = create_signal(None::<String>);
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("tile {key}"),
                    ..CollectionItem::default()
                }}
                editing
                on_open={move |_: CollectionOpen<usize>| opened.update(|opened| *opened += 1)}
                on_rename={move |(_, name): (usize, String)| {
                    renamed.set(Some(name));
                    editing.set(None);
                }}
                on_cancel_edit={move |_: usize| editing.set(None)}
            >||
                <CollectionGrid
                    keys={vec![0usize]}
                    entry_test_id={|key: usize| format!("tile.{key}")}
                    size=TileSize::Large
                    leading={|_| Children::default()}
                >|tile: CollectionEntryHandle<usize>|
                    <Text>{create_memo(move || format!("tile {}", tile.key.get()))}</Text>
                </CollectionGrid>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    harness.frame(vec![crate::Input::Text("Photos".to_owned())]);
    let tile = harness.rect(harness.find("tile.0.row"));
    let picture = Pos2::new(tile.center().x, tile.top() + tile.height() * 0.2);
    harness.click(picture);
    harness.settle();
    assert_eq!(renamed.get_untracked().as_deref(), Some("Photos"));
    assert_eq!(opened.get_untracked(), 0, "the press only ended the rename");

    harness.click(picture);
    harness.settle();
    assert_eq!(opened.get_untracked(), 1);
}
