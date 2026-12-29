use super::*;

#[test]
fn a_sheet_dragged_by_its_grip_as_a_menu_page_leaves_it_still_shows_the_list_as_it_was() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = PagedMenu::scrolled();
    let scrolled = harness.top_of("move").expect("the list is there");
    harness.tap_on("move");
    harness.settle();
    harness.tap_on("move.back");
    harness.frame(Vec::new());
    let grip = harness.center(harness.find("sheet.handle"));
    harness.touch(TouchPhase::Start, grip);
    harness.touch(TouchPhase::Move, grip + vec2(0.0, 30.0));
    harness.touch(TouchPhase::Move, grip + vec2(0.0, 60.0));
    for _ in 0..200 {
        harness.frame(Vec::new());
    }
    assert_eq!(harness.top_of("move.back"), None, "the page left meanwhile");
    // Up to its top again, as the list is higher than the page was.
    let up = pos2(grip.x, 60.0);
    harness.touch(TouchPhase::Move, up);
    harness.pause(Duration::from_millis(200));
    harness.touch(TouchPhase::End, up);
    harness.settle();
    assert_eq!(harness.top_of("move"), Some(scrolled));
}
