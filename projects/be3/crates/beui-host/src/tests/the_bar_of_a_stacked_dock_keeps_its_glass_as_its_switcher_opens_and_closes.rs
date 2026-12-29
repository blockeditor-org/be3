use super::*;
use be_lib_glass_look::NAME;

/// The switcher's scrim comes and goes over some frames, under which a piece that changes at once
/// would flash.
#[test]
fn the_bar_of_a_stacked_dock_keeps_its_glass_as_its_switcher_opens_and_closes() {
    let mut stack = stack();
    stack
        .harness
        .context()
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some(NAME));
    stack.open(2, true);
    stack.harness.settle();
    let glass = |stack: &Stack| {
        let mut panes = stack.harness.document().effect_panes(WindowId::MAIN);
        let bar = stack.harness.rect(stack.harness.find("dock.stack"));
        panes.retain(|(_, pane)| bar.expand(0.5).contains_rect(pane.rect));
        panes.sort_by_key(|(node, _)| stack.harness.document().paint_order(*node));
        panes
    };
    // No pointer rests on the title once a finger let go of it.
    let at = stack.title();
    let still = glass(&stack);
    assert!(!still.is_empty(), "the bar is glass");
    stack.harness.touch(TouchPhase::Start, at);
    stack.harness.touch(TouchPhase::End, at);
    for frame in 0..40 {
        assert_eq!(glass(&stack), still, "opening, {frame} frames on");
        stack.harness.frame(Vec::new());
    }
    let sheets = |stack: &Stack| {
        stack
            .harness
            .document()
            .find_test_ids("sheet.outside")
            .len()
    };
    assert_eq!(sheets(&stack), 1, "the switcher is open");
    let outside = stack.harness.rect(stack.harness.find("sheet.outside"));
    stack.harness.touch(TouchPhase::Start, outside.center());
    stack.harness.touch(TouchPhase::End, outside.center());
    for frame in 0..40 {
        assert_eq!(glass(&stack), still, "closing, {frame} frames on");
        stack.harness.frame(Vec::new());
    }
    stack.harness.settle();
    assert_eq!(glass(&stack), still, "closed");
    assert_eq!(sheets(&stack), 0, "it is closed");
}
