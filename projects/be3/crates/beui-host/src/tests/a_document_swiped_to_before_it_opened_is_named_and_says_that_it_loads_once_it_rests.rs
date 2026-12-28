use super::*;

#[test]
fn a_document_swiped_to_before_it_opened_is_named_and_says_that_it_loads_once_it_rests() {
    let mut stack = stack();
    stack.documents();
    stack.whole.update(|whole| whole.retain(|page| *page != 12));
    // Built anew, it opens again.
    stack.change(|stack| stack.open.update(|open| open.retain(|page| *page != 12)));
    stack.harness.settle();
    stack.opens_in.set(Some(dock::DockOpensIn::After(11)));
    stack.change(|stack| stack.open.update(|open| open.push(12)));
    stack.change(|stack| stack.layout.show(&11));
    stack.harness.settle();

    let named = |stack: &Stack| {
        let document = stack.harness.document();
        document.find_test_id("dock.cover.title").is_some()
    };
    let from = stack.title();
    stack.harness.touch(TouchPhase::Start, from);
    let to = stack.drags(from, &[LEFT / 8.0; 2]);
    stack.harness.pause(Duration::from_secs(2));
    assert!(named(&stack), "held, it says what comes");
    assert!(!stack.loads(), "and not that it loads");
    let to = stack.drags(to, &[LEFT / 4.0; 2]);
    stack.harness.touch(TouchPhase::End, to);
    while stack.left(11).is_some() {
        assert!(!stack.loads(), "it is still on its way");
        stack.harness.frame(Vec::new());
    }
    assert!(stack.loads() && !named(&stack));
    stack.whole.update(|whole| whole.push(12));
    stack.harness.settle();
    assert!(!stack.loads());
    assert_eq!(stack.left(12), Some(0.0));
}
