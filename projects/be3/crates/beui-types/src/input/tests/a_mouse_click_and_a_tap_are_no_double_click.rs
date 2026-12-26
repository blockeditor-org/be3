use super::*;

use crate::window::WindowId;

#[test]
fn a_mouse_click_and_a_tap_are_no_double_click() {
    let start = Instant::now();
    let at = Pos2::new(40.0, 30.0);
    let mut counter = ClickCounter::default();
    counter.count(at, WindowId::MAIN, start);
    assert_eq!(
        counter.count_tap(at, WindowId::MAIN, start + Duration::from_millis(50)),
        1
    );
    counter.finger_lifted(false, start + Duration::from_millis(90));
    assert_eq!(
        counter.count(at, WindowId::MAIN, start + Duration::from_millis(120)),
        1
    );
}
