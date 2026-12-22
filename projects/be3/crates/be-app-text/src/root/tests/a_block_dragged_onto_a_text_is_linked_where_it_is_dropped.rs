use super::*;

/// A block another editor drags over a text shows the caret where a drop would put it, and
/// dropped is embedded there; a text that cannot be changed, and the text's own block, take
/// nothing.
#[test]
fn a_block_dragged_onto_a_text_is_linked_where_it_is_dropped() {
    let own = Uuid::from_u128(7);
    let mut editor: BeuiTest<TextRoot> = BeuiTest::editing(own);
    editor.hold(None, TextBlock::of("one two"));
    editor.run();
    let (block, kind) = (Uuid::from_u128(9), Uuid::from_u128(10));
    let surface = editor.rect_of("text.surface");
    let end = beui::pos2(surface.center().x, surface.top() + 30.0);

    editor.host().set_editable(false);
    editor.run();
    for dropped in [false, true] {
        editor.drag_block(end, block, kind, dropped);
        editor.run();
        assert!(!editor.said().accepts_drag, "it can only be read");
    }
    assert_eq!(editor.take_drops(), [None]);
    editor.host().set_editable(true);
    editor.run();
    editor.drag_block(end, own, kind, true);
    editor.run();
    assert_eq!(editor.take_drops(), [None], "nor into itself");
    assert_eq!(text(&editor), "one two");

    editor.drag_block(end, block, kind, false);
    editor.run();
    assert!(editor.said().accepts_drag);
    editor.snapshot("a_block_dragged_over_a_text_shows_where_it_goes");
    editor.drag_block(end, block, kind, true);
    editor.run();
    assert!(matches!(editor.take_drops()[..], [Some(_)]));
    let written = text(&editor);
    let embeds = written
        .strip_prefix("one two")
        .expect("it goes where it was dropped");
    assert!(embeds.contains(&block.to_string()), "{written}");
}
