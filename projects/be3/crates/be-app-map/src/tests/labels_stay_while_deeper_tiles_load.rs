use super::*;

#[test]
fn labels_stay_while_deeper_tiles_load() {
    let mut editor = editor();
    serve_tiles_with(&mut editor, || {
        labelled_tile(&[("Harbour", "city", 2048, 2048)])
    });
    let shown = |editor: &BeuiTest<MapRoot>| {
        (1..=16)
            .filter(|occurrence| editor.shown(&format!("map.label.Harbour.{occurrence}")))
            .count()
    };

    for _ in 0..5 {
        editor.click("editor.zoom_in");
        assert!(shown(&editor) > 0);
    }
    editor.settle();

    assert!(editor.has_fetches());
    assert!(shown(&editor) > 0);
}
