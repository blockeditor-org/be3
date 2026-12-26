use super::*;

#[test]
fn a_page_that_turns_whole_as_it_slides_in_is_there_and_slides_on() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    for _ in 0..4 {
        stack.harness.frame(Vec::new());
    }
    let before = stack.left(2).expect("it slides in");
    stack.change(|stack| stack.whole.update(|whole| whole.push(2)));
    let after = stack.left(2).expect("it slides on");
    assert!(after > 0.0 && after <= before, "{before} then {after}");
    stack.slides();
    stack.harness.settle();
    assert!(!stack.loads());
}
