use super::*;

/// A row with room names the last two and has the others in a menu, and a phone's switcher lists
/// them. They are the page's own, whatever it lies over, so its owner goes there.
#[test]
fn a_page_tells_the_places_above_it_and_hears_which_is_picked() {
    let mut stack = pages(Vec2::new(1000.0, 700.0));
    let place = |title: &str| dock::DockPathPlace {
        title: title.to_owned(),
        icon: None,
    };
    let above = ["Home", "Work", "Plans"].map(place).to_vec();
    stack.paths.update(|paths| paths.insert(11, above));
    stack.over_the_files();
    stack.change(|stack| stack.open.update(|open| open.retain(|page| *page != 12)));
    stack.harness.settle();
    let there = |stack: &Stack, test_id: &str| {
        let document = stack.harness.document();
        let node = document.find_test_id(test_id);
        node.is_some_and(|node| document.node_rect(node).is_some())
    };
    let named = |stack: &Stack| {
        let place = |at: &usize| there(stack, &format!("dock.tabs.place.{at}"));
        (0..3).filter(place).collect::<Vec<_>>()
    };
    assert_eq!(named(&stack), [1, 2]);
    stack.presses("dock.tabs.place.2");
    stack.presses("dock.tabs.place");
    stack.presses("dock.tabs.place.0");
    let went = |stack: &Stack| stack.went.with_untracked(Clone::clone);
    assert_eq!(went(&stack), [(11, 2), (11, 0)]);
    assert_eq!(stack.closed.get_untracked(), []);

    stack.harness.resize(PHONE_VIEWPORT);
    stack.harness.settle();
    assert_eq!(named(&stack), [0; 0]);
    stack.presses("dock.switch");
    stack.presses("dock.switcher.place.1");
    assert_eq!(went(&stack).last(), Some(&(11, 1)));
    assert!(!there(&stack, "dock.switcher.place.1"), "it closes");
}
