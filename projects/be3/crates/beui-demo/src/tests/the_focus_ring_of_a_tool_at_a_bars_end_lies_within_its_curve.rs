use super::*;

/// The grip, whose piece is narrower than the curve of the bar it is at the end of.
#[test]
fn the_focus_ring_of_a_tool_at_a_bars_end_lies_within_its_curve() {
    let mut test = a_bar_of_many_tools(false);
    let grip = test.rect_of("grip");
    for _ in 0..REVEAL_TICKS {
        press_key(&mut test, beui::Key::Tab);
        let focused = test.document().input().focused();
        if focused.is_some_and(|focused| test.document().node_rect(focused) == Some(grip)) {
            test.snapshot("the_focus_ring_of_a_tool_at_a_bars_end_lies_within_its_curve");
            return;
        }
    }
    panic!("the grip never took the focus");
}
