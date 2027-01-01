use super::*;
use be_lib_window_system::app::SafeArea;

const KEYBOARD: f32 = 320.0;

/// Either half may be the one typed in: both stay above what covers the window's bottom, each with
/// its field in sight.
#[test]
fn two_pages_together_share_what_the_keyboard_leaves_of_the_window() {
    let mut stack = pages(PHONE_VIEWPORT);
    for id in [2, 3] {
        stack.open(id, true);
        stack.harness.settle();
    }
    for id in [
        "dock.switch",
        "dock.switcher.menu.2",
        "dock.switcher.menu.2.dock.put-beside",
    ] {
        let at = stack.harness.center(stack.harness.find(id));
        stack.harness.click(at);
        stack.harness.settle();
    }
    stack.harness.safe_area = SafeArea {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: KEYBOARD,
        keyboard: 0.0,
    };
    stack.harness.settle();
    let clear = PHONE_VIEWPORT.y - KEYBOARD;
    let splitter = stack.harness.find("dock.halves.splitter");
    let splitter = stack.harness.center(splitter).y;
    assert!((splitter - clear / 2.0).abs() < 12.0, "{splitter}");
    for id in [2, 3] {
        let field = stack.harness.find(&format!("field.{id}"));
        let field = stack.harness.rect(field);
        assert!(field.bottom() < clear, "{field:?}");
    }
}
