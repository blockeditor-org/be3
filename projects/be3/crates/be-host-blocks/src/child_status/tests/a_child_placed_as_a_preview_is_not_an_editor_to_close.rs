use super::*;

/// A canvas open in a tab, and drawn as a tile's preview beside it: closing the canvas closes the
/// tab's editor and leaves the tile's.
#[test]
fn a_child_placed_as_a_preview_is_not_an_editor_to_close() {
    let (tab, tile) = ((5, 6), (5, 7));
    let mut placed = Placed::default();
    placed.show((1, 2, 11), vec![shown_in(1, tab.0, tab.1)]);
    let preview = be_wasm_stack_api::ShownPreview::View;
    let drawn = ShownChild {
        preview,
        ..shown_in(2, tile.0, tile.1)
    };
    placed.show((3, 4, 1), vec![drawn]);
    assert!(placed.previews(&tile));
    assert!(!placed.previews(&tab));
}
