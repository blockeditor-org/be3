use super::*;

/// They are along its lower edge, which their own height once reached past.
#[test]
fn a_stacked_docks_marks_are_inside_its_bar() {
    let mut stack = stack();
    stack.harness.resize(PHONE_VIEWPORT);
    stack.documents();
    let rect = |name: &str| stack.harness.rect(stack.harness.find(name));
    let (bar, mark) = (rect("dock.stack"), rect("dock.mark"));
    assert!(
        bar.shrink(1.0).contains_rect(mark),
        "the mark {mark:?} is inside the bar {bar:?}"
    );
}
