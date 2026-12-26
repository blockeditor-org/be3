use super::*;

#[test]
fn a_page_not_whole_once_it_slid_in_says_that_it_loads_until_it_is() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    stack.slides();
    stack.harness.frame(Vec::new());
    assert!(stack.loads(), "it says so from the slide's end on");
    stack.change(|stack| stack.whole.update(|whole| whole.push(2)));
    assert!(!stack.loads());
    stack.change(|stack| stack.whole.update(Vec::clear));
    stack.harness.settle();
    assert!(!stack.loads(), "a page that was whole stays");
}
