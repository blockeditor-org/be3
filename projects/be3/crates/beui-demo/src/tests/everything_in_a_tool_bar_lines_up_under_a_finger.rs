use super::*;

/// On the narrowest phone: the field, the select and every kind of button are as high.
#[test]
fn everything_in_a_tool_bar_lines_up_under_a_finger() {
    let mut test = alone(Vec2::new(360.0, 640.0), Page::Buttons);
    reveal(&mut test, "demo.toolbar-mixed");
    test.settle();
    test.snapshot("everything_in_a_tool_bar_under_a_finger");
}
