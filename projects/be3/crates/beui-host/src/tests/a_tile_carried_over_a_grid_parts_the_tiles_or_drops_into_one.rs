use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::Frame;
use crate::styled::*;

/// A tile that is dragged is not selected. Over the side of a tile it would go among the tiles,
/// which part there; over the middle of a tile that takes it, into that tile, which parts
/// nothing. Past the last tile it goes after it, and Ctrl+Shift and an arrow move the focused
/// tile without a pointer.
#[test]
fn a_tile_carried_over_a_grid_parts_the_tiles_or_drops_into_one() {
    let _root = crate::reactive::RootScope::new();
    let selected = create_signal::<Vec<usize>>(Vec::new());
    let keys = create_signal((0usize..5).collect::<Vec<_>>());
    let filed = create_signal(None::<usize>);
    let moved = move |key: usize, after: Option<usize>| {
        let mut moved = keys.get_untracked();
        crate::drag::move_after(&mut moved, key, after);
        moved
    };
    // Tile 3 takes a drop into it, and every place among the tiles that moves one.
    let drops = RowDrops::new(
        move |&key: &usize| {
            move |drop: &RowDrop<usize>| match drop {
                RowDrop::Into(into) => *into == 3,
                RowDrop::Among { after, .. } => moved(key, *after) != keys.get_untracked(),
            }
        },
        move |key: usize, drop: RowDrop<usize>| match drop {
            RowDrop::Into(_) => filed.set(Some(key)),
            RowDrop::Among { after, .. } => keys.set(moved(key, after)),
        },
    );
    let width = create_signal(Size::Custom(500.0));
    let document = build_node(move || {
        view! {
            <Frame width={width} height={Size::Custom(600.0)}>
                <Collection
                    item={|key: usize| CollectionItem { label: format!("tile {key}"), ..CollectionItem::default() }}
                    drag={|keys: Vec<usize>| Some(crate::drag::Carry::new(keys[0]))}
                    drops={vec![drops.clone()]}
                    on_open={move |CollectionOpen { key, .. }: CollectionOpen<usize>| selected.update(|selected| selected.push(key))}
                >||
                    <CollectionGrid
                        keys={keys}
                        entry_test_id={|key: usize| format!("tile.{key}")}
                        size=TileSize::Small
                        leading={|_| Children::default()}
                    >|tile: CollectionEntryHandle<usize>|
                        <Text>{create_memo(move || format!("tile {}", tile.key.get()))}</Text>
                    </CollectionGrid>
                </Collection>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let tile = |harness: &Harness, key: usize| {
        let tile = harness
            .document()
            .find_test_id(&format!("tile.{key}.row"))
            .expect("the tile");
        harness.rect(tile)
    };
    let resting: Vec<_> = (0..5).map(|key| tile(&harness, key)).collect();
    let (first, second, third) = (resting[0], resting[1], resting[3]);
    assert_eq!(first.top(), second.top(), "the first two tiles share a row");
    let from = resting[4].center();
    let lift = |harness: &mut Harness| {
        harness.down(from, PointerButton::Primary);
        harness.hover(from + Vec2::new(0.0, 10.0));
    };
    let drop_at = |harness: &mut Harness, at: Pos2| {
        harness.hover(at);
        harness.up(at, PointerButton::Primary);
        harness.settle();
        keys.get_untracked()
    };

    lift(&mut harness);
    let left_of_second = Pos2::new(second.left() + second.width() * 0.1, second.center().y);
    harness.hover(left_of_second);
    harness.settle();
    let parted = tile(&harness, 1);
    assert!(
        parted.left() >= second.right(),
        "the second tile glides a whole tile along to open a gap before it: {second:?} -> {parted:?}"
    );
    assert_eq!(tile(&harness, 0), first, "the first tile stays");
    assert_ne!(
        tile(&harness, 3),
        third,
        "the tiles after the gap move along too"
    );
    harness.hover(third.center());
    harness.settle();
    assert_eq!(
        (tile(&harness, 1), tile(&harness, 3)),
        (second, third),
        "a drop into a tile parts no tiles, so the gap closes"
    );
    assert_eq!(drop_at(&mut harness, third.center()), [0, 1, 2, 3, 4]);
    assert_eq!(
        filed.get_untracked(),
        Some(4),
        "the middle of a tile that takes it goes into it"
    );

    lift(&mut harness);
    harness.hover(left_of_second);
    harness.key(Key::Escape, Modifiers::NONE);
    harness.settle();
    assert_eq!(tile(&harness, 1), second, "nothing stays parted");
    assert_eq!(
        drop_at(&mut harness, left_of_second),
        [0, 1, 2, 3, 4],
        "Escape put it down"
    );

    lift(&mut harness);
    assert_eq!(
        drop_at(&mut harness, left_of_second),
        [0, 4, 1, 2, 3],
        "the left side of a tile goes after the tile before it"
    );
    assert_eq!(
        tile(&harness, 4),
        second,
        "the gap closes with the tile in it"
    );
    let right_of_first = Pos2::new(first.left() + first.width() * 0.9, first.center().y);
    lift(&mut harness);
    assert_eq!(
        drop_at(&mut harness, right_of_first),
        [0, 3, 4, 1, 2],
        "the right side of a tile goes after it"
    );
    harness.down(first.center(), PointerButton::Primary);
    harness.hover(first.center() + Vec2::new(0.0, 10.0));
    let past_the_last = Pos2::new(resting[4].right() + 4.0, resting[4].center().y);
    assert_eq!(
        drop_at(&mut harness, past_the_last),
        [3, 4, 1, 2, 0],
        "past the last tile, along its row, goes after it"
    );
    assert_eq!(
        selected.get_untracked(),
        Vec::<usize>::new(),
        "a drag is no click: nothing was selected"
    );

    harness.click(second.center());
    harness.settle();
    assert_eq!(
        selected.get_untracked(),
        [4],
        "a press after a drag selects again"
    );
    harness.chord(Key::ArrowRight);
    harness.settle();
    assert_eq!(
        keys.get_untracked(),
        [3, 1, 4, 2, 0],
        "Ctrl+Shift and an arrow move the focused tile to the nearest place that way"
    );

    width.set(Size::Custom(100.0));
    harness.settle();
    let (above, below) = (tile(&harness, 3), tile(&harness, 1));
    assert_eq!(
        above.left(),
        below.left(),
        "one tile fits across, so they are in a column"
    );
    harness.down(tile(&harness, 0).center(), PointerButton::Primary);
    harness.hover(tile(&harness, 0).center() + Vec2::new(0.0, 10.0));
    let between = Pos2::new(above.right() - 2.0, above.bottom() + 1.0);
    assert!(between.y < below.top());
    assert_eq!(
        drop_at(&mut harness, between),
        [3, 0, 1, 4, 2],
        "the space between two of them takes a drop too"
    );
}
