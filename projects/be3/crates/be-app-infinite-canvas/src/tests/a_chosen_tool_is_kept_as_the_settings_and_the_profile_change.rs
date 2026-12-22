use super::*;

#[test]
fn a_chosen_tool_is_kept_as_the_settings_and_the_profile_change() {
    let mut editor = editor(&[]).with_top_bar(false);
    let display = display_settings_here(&mut editor);
    editor.click("infinite-canvas.dock.tool.Rectangle");
    keep_pen_draws(&mut editor, display, true);
    let chosen =
        |editor: &BeuiTest<CanvasRoot>| pressed(editor, "infinite-canvas.dock.tool.Rectangle");
    assert!(chosen(&editor), "the settings leave a chosen tool alone");

    editor.pick_menu("canvas.profile.vector");
    assert!(chosen(&editor), "and so does a profile that has it");
}
