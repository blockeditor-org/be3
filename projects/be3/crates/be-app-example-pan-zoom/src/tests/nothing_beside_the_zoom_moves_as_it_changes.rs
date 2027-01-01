use super::*;

#[test]
fn nothing_beside_the_zoom_moves_as_it_changes() {
    let mut test = editor();
    let before = (test.rect_of("editor.zoom"), test.rect_of("editor.zoom_in"));
    for factor in [0.1, 1.5, 7.0, 10.0, 3.0, 9.0] {
        test.zoom("pan_zoom.stage", factor);
        let after = (test.rect_of("editor.zoom"), test.rect_of("editor.zoom_in"));
        assert_eq!(after, before, "at {}", test.label("editor.zoom"));
    }
}
