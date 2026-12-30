use super::*;

/// A canvas in no dock, as one over the whole window is, draws its own bars: none of them while a
/// child it placed shows its own.
#[test]
fn a_canvas_hides_its_tools_while_a_child_holds_its_chrome() {
    let mut editor = editor(&[]);
    editor.run();
    assert!(editor.shown("infinite-canvas.dock"));
    editor.set_chrome(FrameChrome::Held);
    assert!(!editor.shown("infinite-canvas.dock"));
    assert!(!editor.shown("infinite-canvas.mode"));
    editor.set_chrome(FrameChrome::Drawn);
    assert!(editor.shown("infinite-canvas.dock"));
}
