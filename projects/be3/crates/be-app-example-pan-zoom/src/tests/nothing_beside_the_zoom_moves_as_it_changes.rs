use super::*;

#[test]
fn nothing_beside_the_zoom_moves_as_it_changes() {
    let (test, editor) = editor();
    let mut test = test.in_viewport();
    test.run();
    let before = (test.rect_of("editor.zoom"), test.rect_of("editor.zoom_in"));
    for scale in [1.0, 0.07, 0.44, 4.44, 14.44, 24.44, 32.0] {
        editor.zoom_to(scale);
        test.run();
        let after = (test.rect_of("editor.zoom"), test.rect_of("editor.zoom_in"));
        assert_eq!(after, before, "at {}", test.label("editor.zoom"));
    }
}
