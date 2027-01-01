use super::*;

/// A canvas open in a tab, and drawn as a tile's preview beside it: from when it opens, before its
/// placer is told of it, this device does not host the canvas for the tile, and closing the canvas
/// closes the tab's editor alone.
#[test]
fn an_editor_opened_as_a_preview_is_not_hosted_for_nor_closed() {
    let mut editors = StackEditors::default();
    let app: Arc<AppManifest> = Arc::new(app());
    let (canvas, tile) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let (shell, tab) = ((5, 1), (5, 2));
    for (key, block, preview) in [
        (shell, Uuid::from_u128(3), false),
        (tab, canvas, false),
        ((5, 3), canvas, true),
        ((5, 4), tile, true),
    ] {
        let opened = Opened {
            app: Arc::clone(&app),
            editor: Uuid::nil(),
            block: Some(block),
            view: None,
            preview,
        };
        editors.opened.insert(key, opened);
    }
    let mut hosted = editors.editing();
    hosted.sort_unstable();
    assert_eq!(hosted, [canvas, Uuid::from_u128(3)]);

    let mut close = |block| {
        let mut acting = Acting {
            editors: &mut editors,
            showing: Some(Uuid::from_u128(3)),
        };
        acting.close_placed(shell, block)
    };
    assert!(close(canvas));
    assert!(!close(canvas), "its tile's stays");
    assert!(!close(tile));
    assert_eq!(editors.closing, [tab]);
}
