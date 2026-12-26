use super::*;

#[test]
fn a_page_still_loading_a_moment_after_it_slid_in_shows_what_it_says_itself() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    stack.slides();
    stack.harness.frame(Vec::new());
    assert!(stack.loads());
    stack.harness.advance(unstyled::settle::LOADING_GRACE);
    stack.harness.settle();
    assert!(!stack.loads());
    stack.harness.click(Pos2::ZERO + VIEWPORT / 2.0);
    assert_eq!(stack.pressed.get_untracked(), 1, "it can be used as it is");
}
