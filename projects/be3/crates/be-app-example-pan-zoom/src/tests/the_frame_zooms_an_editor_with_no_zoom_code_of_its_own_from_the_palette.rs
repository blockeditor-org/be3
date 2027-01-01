use super::*;

/// The example only makes its camera (`EditorExt::camera`): the frame registers `editor.zoom-in`
/// and the rest, the palette runs them, and its zoom bar shows them.
#[test]
fn the_frame_zooms_an_editor_with_no_zoom_code_of_its_own_from_the_palette() {
    let mut test = editor();
    for (action, zoom) in [
        ("editor.zoom-in", "82%"),
        ("editor.zoom-out", "65%"),
        ("editor.zoom-reset", "100%"),
        ("editor.zoom-fit", "65%"),
    ] {
        test.run_action(action);
        test.settle();
        assert_eq!(test.label("editor.zoom"), zoom, "{action}");
    }
}
