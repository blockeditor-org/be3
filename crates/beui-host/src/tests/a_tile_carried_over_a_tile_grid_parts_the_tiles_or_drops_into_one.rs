use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::Frame;
use crate::styled::*;

/// A tile carried out of a tile grid reports `on_drag_start` and is not selected; over the
/// grid, its api says where it would go: on the side of a tile, among the tiles, which part
/// there, and over the middle of a tile that takes it, into that tile, which parts nothing.
#[test]
fn a_tile_carried_over_a_tile_grid_parts_the_tiles_or_drops_into_one() {
    let _root = crate::reactive::RootScope::new();
    let started = create_signal::<Vec<usize>>(Vec::new());
    let selected = create_signal::<Vec<usize>>(Vec::new());
    let api = ComponentRef::<TileGridApi<usize>>::new();
    let document = build_node(move || {
        view! {
            <Frame width={Size::Custom(400.0)} height={Size::Custom(400.0)}>
                <TileGrid
                    api
                    keys={(0usize..5).collect::<Vec<_>>()}
                    item={|key: usize| TileItem { label: format!("tile {key}"), description: String::new() }}
                    selected=None
                    reorder=true
                    tile_test_id={|key: usize| format!("tile.{key}")}
                    on_select={move |key: usize| selected.update(|selected| selected.push(key))}
                    on_drag_start={move |key: usize| started.update(|started| started.push(key))}
                >|face: TileFace<usize>|
                    <Frame width={Size::Custom(80.0)} height={Size::Custom(60.0)}>
                        <Text>{format!("tile {}", face.key)}</Text>
                    </Frame>
                </TileGrid>
            </Frame>
        }
    });
    // Tile 3 takes a drop into it; every place among the tiles takes one.
    let allow = |drop: &TileDrop<usize>| match drop {
        TileDrop::Into(key) => *key == 3,
        TileDrop::Among { .. } => true,
    };
    let mut harness = Harness::new(document);
    harness.settle();
    let over = |harness: &mut Harness, at: Pos2| {
        with_installed(harness.document_mut(), |_| {
            api.get().drag_over(Some(at), allow)
        })
    };
    let tile = |harness: &Harness, key: usize| {
        let tile = harness
            .document()
            .find_test_id(&format!("tile.{key}"))
            .expect("the tile");
        harness.rect(tile)
    };
    let resting: Vec<_> = (0..5).map(|key| tile(&harness, key)).collect();
    let (first, second, third) = (resting[0], resting[1], resting[3]);
    assert_eq!(first.top(), second.top(), "the first two tiles share a row");

    let from = resting[4].center();
    harness.down(from, PointerButton::Primary);
    harness.hover(from + Vec2::new(0.0, 10.0));
    harness.hover(from + Vec2::new(0.0, 20.0));
    assert_eq!(
        started.get_untracked(),
        [4],
        "a press that travels starts a drag"
    );

    let left_of_second = Pos2::new(second.left() + second.width() * 0.1, second.center().y);
    let at = over(&mut harness, left_of_second);
    assert_eq!(
        at,
        Some(TileDragOver {
            tile: 1,
            drop: Some(TileDrop::Among { after: Some(0) }),
        }),
        "the left side of a tile goes after the tile before it"
    );
    harness.settle();
    let parted = tile(&harness, 1);
    assert!(
        parted.left() >= second.right(),
        "the second tile glides a whole tile along to open a gap before it: {second:?} -> {parted:?}"
    );
    assert_eq!(tile(&harness, 0), first, "the first tile stays");
    let moved = tile(&harness, 3);
    assert_ne!(moved, third, "the tiles after the gap move along too");

    let at = over(&mut harness, moved.center());
    assert_eq!(
        at,
        Some(TileDragOver {
            tile: 3,
            drop: Some(TileDrop::Into(3)),
        }),
        "the middle of a tile that takes it, where it now is, goes into it"
    );
    harness.settle();
    assert_eq!(
        (tile(&harness, 1), tile(&harness, 3)),
        (second, third),
        "a drop into a tile parts no tiles, so the gap closes"
    );

    let right_of_first = Pos2::new(first.left() + first.width() * 0.9, first.center().y);
    assert_eq!(
        over(&mut harness, right_of_first).and_then(|over| over.drop),
        Some(TileDrop::Among { after: Some(0) }),
        "the right side of a tile goes after it"
    );
    harness.settle();
    let last = tile(&harness, 4);
    assert_eq!(
        over(&mut harness, Pos2::new(last.right() + 4.0, last.center().y)),
        Some(TileDragOver {
            tile: 4,
            drop: Some(TileDrop::Among { after: Some(4) }),
        }),
        "past the last tile, along its row, goes after it"
    );
    harness.settle();
    assert_eq!(
        tile(&harness, 3),
        third,
        "a gap after the last tile moves none before it"
    );

    let at = over(&mut harness, third.center());
    assert_eq!(at.and_then(|over| over.drop), Some(TileDrop::Into(3)));
    harness.settle();
    harness.hover(third.center());
    harness.up(third.center(), PointerButton::Primary);
    with_installed(harness.document_mut(), |_| api.get().drag_end(false));
    harness.settle();
    assert_eq!(
        selected.get_untracked(),
        Vec::<usize>::new(),
        "a drag is no click: nothing was selected"
    );
    assert_eq!(tile(&harness, 1), second, "nothing stays parted");

    harness.click(resting[2].center());
    harness.settle();
    assert_eq!(
        selected.get_untracked(),
        [2],
        "a press after a drag selects again"
    );
}
