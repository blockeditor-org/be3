use super::*;

#[test]
fn a_chosen_tool_is_kept_as_the_profile_changes() {
    let mut editor = editor(&[]).with_top_bar(false);
    editor.click("infinite-canvas.dock.tool.Rectangle");
    editor.pick_menu("canvas.profile.vector");
    assert!(pressed(&editor, "infinite-canvas.dock.tool.Rectangle"));
}
