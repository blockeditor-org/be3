use super::*;

const ALT: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::NONE
};
const WIDE: Vec2 = Vec2::new(1000.0, 700.0);

fn back_to(page: &str) -> Option<String> {
    Some(format!("Back to {page}"))
}

fn focused(stack: &Stack) -> Option<u64> {
    let document = stack.harness.document();
    let around = document.focus_ancestry();
    let mut pages = [FILES, 10, 11, 12].into_iter();
    pages.find(|page| {
        let page = document.find_test_id(&format!("content.{page}"));
        page.is_some_and(|page| around.contains(&page))
    })
}

/// It lies in the tab of the other, which has its name and is closed whole.
#[test]
fn a_page_over_another_goes_back_to_it_by_the_row_a_key_the_mouse_and_its_path() {
    let mut stack = pages(WIDE);
    stack.presses("field.1");
    stack.over_the_files();
    assert_eq!(stack.stands(), (vec![12], vec![], back_to("Page 11")));
    assert_eq!(focused(&stack), Some(12), "it takes the keyboard");
    let nodes = stack.harness.accessible();
    let tabs = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Tab);
    assert_eq!(tabs.count(), 1);

    stack.presses("dock.tabs.back");
    assert_eq!(stack.stands(), (vec![11], vec![12], back_to("Page 10")));
    assert_eq!(focused(&stack), Some(11));

    stack.harness.key(Key::ArrowLeft, ALT);
    stack.harness.settle();
    let still = (vec![11], vec![], back_to("Page 10"));
    assert_eq!(stack.stands(), still, "in a field it goes back a word");
    stack.presses("content.11");
    stack.harness.key(Key::ArrowLeft, ALT);
    stack.harness.settle();
    assert_eq!(stack.stands(), (vec![10], vec![11], back_to("Files")));

    let at = stack.harness.center(stack.harness.find("content.10"));
    let button = PointerButton::Back;
    for pressed in [true, false] {
        stack.harness.frame(vec![Input::PointerButton {
            pos: at,
            button,
            pressed,
        }]);
    }
    stack.harness.settle();
    assert_eq!(stack.stands(), (vec![FILES], vec![10], None));
    assert_eq!(focused(&stack), Some(FILES));

    stack.over_the_files();
    stack.presses("dock.tabs.place.1");
    assert_eq!(stack.stands(), (vec![10], vec![12, 11], back_to("Files")));
}
