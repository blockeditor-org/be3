use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;
use crate::styled::{Frame, List};
use crate::unstyled::TreeItem;

/// A tree's or a tile grid's focused item taken away hands the keyboard to the item now in its
/// place, as a list a row is deleted from keeps it.
#[test]
fn a_collection_keeps_the_keyboard_when_its_focused_item_is_taken_away() {
    let _root = crate::reactive::RootScope::new();
    let rows = create_signal(vec![0usize, 1, 2, 3]);
    let tiles = create_signal(vec![0usize, 1, 2, 3]);
    let opened = create_signal(Vec::<String>::new());
    let document = build_node(move || {
        view! {
            <List spacing=Space::Md>
                <Frame height={Size::Custom(200.0)}>
                    <Tree
                        keys={rows}
                        item={|key: usize| TreeItem { label: format!("row {key}"), depth: 0, expandable: false, expanded: false }}
                        selected=None
                        row_test_id={|key: usize| format!("row.{key}")}
                        on_open={move |key: usize| opened.update(|opened| opened.push(format!("row {key}")))}
                    >|row: TreeRowFace<usize>|
                        <Text>{format!("row {}", row.key)}</Text>
                    </Tree>
                </Frame>
                <Frame width={Size::Custom(400.0)} height={Size::Custom(200.0)}>
                    <TileGrid
                        keys={tiles}
                        item={|key: usize| TileItem { label: format!("tile {key}"), description: String::new() }}
                        selected=None
                        tile_test_id={|key: usize| format!("tile.{key}")}
                        on_open={move |key: usize| opened.update(|opened| opened.push(format!("tile {key}")))}
                    >|face: TileFace<usize>|
                        <Frame width={Size::Custom(80.0)} height={Size::Custom(40.0)}>
                            <Text>{format!("tile {}", face.key)}</Text>
                        </Frame>
                    </TileGrid>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let center = |harness: &Harness, id: &str| {
        let node = harness.document().find_test_id(id).expect(id);
        harness.center(node)
    };
    let enter = |harness: &mut Harness| {
        harness.key(Key::Enter, Modifiers::NONE);
        harness.frame(Vec::new());
        opened.with_untracked(|opened| opened.last().cloned().unwrap_or_default())
    };

    harness.click(center(&harness, "row.1.row"));
    harness.frame(Vec::new());
    rows.set(vec![0, 2, 3]);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        enter(&mut harness),
        "row 2",
        "the row now in the taken row's place has the keyboard"
    );

    harness.click(center(&harness, "tile.3"));
    harness.frame(Vec::new());
    tiles.set(vec![0, 1, 2]);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        enter(&mut harness),
        "tile 2",
        "the last tile taken hands the keyboard to the one before"
    );
}
