use super::*;
use crate::ClipItem;
use crate::clipboard::formats;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::Frame;
use crate::styled::*;

/// A grid is one Tab stop with the arrows inside it: Left and Right go along, Up and Down
/// to the nearest tile of the row above or below as the tiles wrapped, Enter opens, and a
/// paste reaches the grid with the key of the tile the focus is on.
#[test]
fn a_grid_moves_by_rows_and_pastes_into_the_focused_tile() {
    let _root = crate::reactive::RootScope::new();
    let opened = create_signal::<Vec<usize>>(Vec::new());
    let pasted = create_signal::<Vec<(usize, String)>>(Vec::new());
    let document = build_node(move || {
        view! {
            <Frame width={Size::Custom(420.0)} height={Size::Custom(400.0)}>
                <Collection
                    item={|key: usize| CollectionItem { label: format!("tile {key}"), ..CollectionItem::default() }}
                    pastes={|key: usize| match key % 2 {
                        0 => vec![formats::TEXT.to_owned()],
                        _ => Vec::new(),
                    }}
                    on_paste={move |(key, clip): (usize, ClipItem)| {
                        pasted.update(|pasted| pasted.push((key, clip.as_text().unwrap_or_default())))
                    }}
                    on_open={move |CollectionOpen { key, .. }: CollectionOpen<usize>| opened.update(|opened| opened.push(key))}
                >||
                    <CollectionGrid
                        keys={(0usize..7).collect::<Vec<_>>()}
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
    harness.frame(Vec::new());
    let tile = |harness: &Harness, key: usize| {
        let tile = harness
            .document()
            .find_test_id(&format!("tile.{key}.row"))
            .expect("the tile");
        harness.center(tile)
    };
    let (first, fourth) = (tile(&harness, 0), tile(&harness, 3));
    assert!(
        fourth.y > first.y,
        "the tiles wrap into rows: {first:?} {fourth:?}"
    );
    let per_row = (0..7)
        .take_while(|key| tile(&harness, *key).y == first.y)
        .count();
    assert!(per_row > 1, "several tiles share a row");

    let open_after = |harness: &mut Harness, keys: &[Key]| {
        for key in keys {
            harness.key(*key, Modifiers::NONE);
        }
        harness.key(Key::Enter, Modifiers::NONE);
        harness.frame(Vec::new());
        opened.with_untracked(|opened| *opened.last().expect("Enter opened a tile"))
    };
    harness.click(tile(&harness, 1));
    harness.frame(Vec::new());
    assert_eq!(
        open_after(&mut harness, &[]),
        1,
        "Enter opens the tile with the focus"
    );
    assert_eq!(open_after(&mut harness, &[Key::ArrowRight]), 2);
    assert_eq!(
        open_after(&mut harness, &[Key::ArrowLeft, Key::ArrowDown]),
        1 + per_row,
        "Down goes to the tile beneath, in the next row"
    );
    assert_eq!(
        open_after(&mut harness, &[Key::ArrowUp]),
        1,
        "and Up comes back"
    );
    assert_eq!(
        open_after(&mut harness, &[Key::PageDown]),
        6,
        "PageDown goes down as many rows as fit, here to the last row's one tile"
    );
    assert_eq!(
        open_after(&mut harness, &[Key::PageUp]),
        1,
        "and PageUp back to the top row, in the column the walk began in"
    );
    assert_eq!(open_after(&mut harness, &[Key::End]), 6);
    assert_eq!(open_after(&mut harness, &[Key::Home]), 0);

    let output = harness.frame(pressed_with(Key::V, Modifiers::CTRL));
    assert_eq!(
        output.main().window.requests.pastes,
        [formats::TEXT],
        "the grid asks for what the focused tile takes"
    );
    harness.frame(vec![Input::Paste(ClipItem::text("hello"))]);
    assert_eq!(pasted.get_untracked(), [(0, "hello".to_owned())]);
    harness.key(Key::ArrowRight, Modifiers::NONE);
    harness.frame(vec![Input::Paste(ClipItem::text("tile 3"))]);
    assert_eq!(
        pasted.get_untracked().len(),
        1,
        "a tile that takes no paste hears none: text pasted there is typed, as a jump"
    );
    assert_eq!(
        open_after(&mut harness, &[]),
        3,
        "typing jumped to the tile it names"
    );
}
