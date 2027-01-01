use super::*;

#[test]
fn a_tall_picture_in_a_list_and_a_tall_canvas_are_seen_whole_too() {
    let mut editor = editor_in(Vec2::new(412.0, 3000.0), BARS);
    tell_canvas(&mut editor);
    let wide = place(&editor, 2);
    assert!(wide.width() > 400.0, "{wide:?} has room");
    editor.set_size(Vec2::new(412.0, 915.0));
    let high = page(&editor) - AROUND;
    for (widget, line) in [(0, 1), (1, 3), (2, 6)] {
        let line = lines(&text(&editor))[line].start;
        area(&editor).scroll_to(ScrollAnchor {
            line_start: line,
            within: 0.0,
        });
        editor.run();
        let rect = place(&editor, widget);
        assert!((rect.height() - high).abs() < 2.0, "{widget}: {rect:?}");
    }
}
