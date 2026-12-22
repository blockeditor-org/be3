use super::*;
use be_sdk_beui::beui::Vec2;

/// A badge that followed the pen would be a change of an e-paper screen for each of its samples.
#[test]
fn a_tools_badge_follows_a_hovering_mouse_and_not_a_pen() {
    let mut editor = editor(&[]);
    editor.click("infinite-canvas.dock.tool.Rectangle");
    let center = editor.rect_of("infinite-canvas.canvas").center();
    editor.hover(center);
    editor.snapshot("a_tools_badge_follows_a_hovering_mouse");
    editor.pen(PenPhase::Move, center + Vec2::new(60.0, 40.0), 0.0);
    editor.snapshot("a_tools_badge_does_not_follow_a_hovering_pen");
}
