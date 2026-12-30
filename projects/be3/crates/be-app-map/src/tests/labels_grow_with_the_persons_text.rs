use super::*;

#[test]
fn labels_grow_with_the_persons_text() {
    let mut editor = editor();
    serve_tiles_with(&mut editor, || {
        labelled_tile(&[("Harbour", "city", 2048, 2048)])
    });
    let usual = editor.rect_of("map.label.Harbour.1");

    editor.body_text(24.0);
    editor.run();
    let larger = editor.rect_of("map.label.Harbour.1");
    assert!(
        larger.height() > 1.5 * usual.height() && larger.width() > 1.5 * usual.width(),
        "{usual:?} to {larger:?}"
    );
}
