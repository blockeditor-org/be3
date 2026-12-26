use super::*;

#[test]
fn a_stacked_docks_page_slides_in_from_the_frame_that_opens_it() {
    let mut stack = stack();
    stack.whole.update(|whole| whole.push(2));
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    assert_eq!(stack.left(2), Some(VIEWPORT.x));
    let lefts = stack.slides();
    assert!(lefts.len() > 5, "{lefts:?}");
}
