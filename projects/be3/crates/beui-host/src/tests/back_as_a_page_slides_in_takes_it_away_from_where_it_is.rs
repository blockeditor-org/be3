use super::*;

#[test]
fn back_as_a_page_slides_in_takes_it_away_from_where_it_is() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    for _ in 0..4 {
        stack.harness.frame(Vec::new());
    }
    stack.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    let caught = stack.left(2).expect("it slides in");
    assert!(caught > 0.0 && caught < VIEWPORT.x);
    assert!(stack.layout.is_shown(&FILES), "the page beneath is seen");
    stack.harness.frame(Vec::new());
    assert!(stack.left(2).expect("it slides out") > caught);
    stack.harness.settle();
    assert_eq!(stack.left(1), Some(0.0));
    stack.open(3, true);
    stack.harness.settle();
    assert!(
        !stack.layout.is_shown(&FILES),
        "nor is it once the slide is over"
    );
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(2)]);
}
