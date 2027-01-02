use super::*;
use std::time::Duration;

#[test]
fn a_scroll_goes_a_short_way_whole() {
    let mut test = alone(PHONE, Page::Rows);
    reveal(&mut test, "demo.jump");
    let before = test.rect_of("demo.jump.1").top();
    test.click("demo.jump.further");
    let after = test.rect_of("demo.jump.1").top();
    assert!(after < before - 100.0, "it is at its new place at once");
    for step in [16, 16, 32] {
        test.advance(Duration::from_millis(step));
        test.frame(Vec::new());
        test.record();
        assert_eq!(
            test.rect_of("demo.jump.1").top(),
            after,
            "only the picture moves"
        );
    }
    test.advance(Duration::from_millis(180));
    test.settle();
    test.record();
    test.snapshot("a_scroll_goes_a_short_way_whole");
}
