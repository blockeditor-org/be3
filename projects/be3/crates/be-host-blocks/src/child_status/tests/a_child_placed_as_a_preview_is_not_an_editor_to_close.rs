use super::*;

/// A canvas open in a tab, and drawn as a tile's preview beside it: closing the canvas closes the
/// tab's editor and leaves the tile's, until the tile's is worked in.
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
    placed.show((3, 4, 1), vec![drawn.clone()]);
    assert!(placed.previews(&tile));
    assert!(!placed.previews(&tab));

    // The blocks open in an editor are looked at again, to host them, though none opened.
    let before = crate::serving::roles_revision();
    let worked_in = ShownChild {
        preview: be_wasm_stack_api::ShownPreview::None,
        ..drawn
    };
    placed.show((3, 4, 1), vec![worked_in]);
    assert!(!placed.previews(&tile));
    assert_ne!(crate::serving::roles_revision(), before);
}
