use super::*;

use be_type_example_counter::CounterContent;

/// A revision preview an editor asked for is let go of as the editor drops it, whether it opened
/// by then or opens after, and as the editor closes: none stays open behind it.
#[test]
fn a_revision_preview_is_let_go_as_its_editor_drops_it_or_closes() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (block, head) = saved_counter();
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);

    let preview = editor.preview(block, head);
    editor.previewed(&preview);
    assert_eq!(previews_of(block), [false], "open while it is held");
    editor.let_go(preview);
    assert_eq!(previews_of(block), [true]);

    let early = editor.preview(block, head);
    editor.let_go(early);
    editor.until("the preview dropped as it opened is let go of", |_| {
        previews_of(block) == [true, true]
    });

    let open = editor.preview(block, head);
    editor.previewed(&open);
    let _opening = editor.preview(block, head);
    editor.close();
    editor.until("those of the closed editor are let go of", |_| {
        previews_of(block) == [true; 4]
    });
}
