use super::*;

#[test]
fn a_side_pane_of_a_stacked_dock_goes_as_its_document() {
    let mut stack = stack();
    stack.harness.resize(PHONE_VIEWPORT);
    stack.documents();
    let marks = |stack: &Stack| {
        let harness = &stack.harness;
        let marks = harness.document().find_test_ids("dock.mark");
        let rects = marks.into_iter().map(|mark| harness.rect(mark));
        rects.collect::<Vec<_>>()
    };
    let of_the_document = marks(&stack);
    assert_eq!(of_the_document.len(), 3);

    for (by, neighbour) in [(LEFT, 12), (RIGHT, 10)] {
        stack.whole.update(|whole| whole.push(ABOUT));
        stack.change(|stack| stack.open.update(|open| open.push(ABOUT)));
        stack.harness.settle();
        assert_eq!(stack.left(ABOUT), Some(0.0));
        assert_eq!(marks(&stack), of_the_document, "it has none of its own");

        stack.swipe(by);
        stack.harness.settle();
        assert_eq!(stack.left(neighbour), Some(0.0));
        stack.change(|stack| stack.open.update(|open| open.retain(|page| *page != ABOUT)));
        stack.change(|stack| stack.layout.show(&11));
        stack.harness.settle();
    }

    stack.change(|stack| stack.open.update(|open| open.push(ABOUT)));
    stack.harness.settle();
    let title = stack.harness.center(stack.harness.find("dock.switch"));
    stack.harness.click(title);
    stack.harness.settle();
    let document = stack.harness.document();
    let card = |page: u64| document.find_test_id(&format!("dock.switcher.tab.{page}"));
    assert_eq!([10, 11, 12].map(|page| card(page).is_some()), [true; 3]);
    assert!(card(ABOUT).is_none());
}
