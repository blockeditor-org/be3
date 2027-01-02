use super::*;
use std::time::Duration;

/// Each press comes while the pictures of the one before still move.
#[test]
fn a_scroll_cut_short_on_its_way_goes_on_from_the_last_place() {
    let mut test = alone(PHONE, Page::Rows);
    reveal(&mut test, "demo.jump");
    for button in ["demo.jump.further", "demo.jump.end", "demo.jump.start"] {
        test.click(button);
        for step in [8, 32] {
            test.advance(Duration::from_millis(step));
            test.frame(Vec::new());
            test.record();
        }
    }
    test.advance(Duration::from_millis(220));
    test.settle();
    test.record();
    test.snapshot("a_scroll_cut_short_on_its_way_goes_on_from_the_last_place");
}
