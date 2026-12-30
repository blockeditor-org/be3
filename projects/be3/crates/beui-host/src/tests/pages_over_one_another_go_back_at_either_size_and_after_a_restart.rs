use super::*;

const WIDE: Vec2 = Vec2::new(1000.0, 700.0);

#[test]
fn pages_over_one_another_go_back_at_either_size_and_after_a_restart() {
    let back_to = |page: &str| Some(format!("Back to {page}"));
    let mut stack = pages(PHONE_VIEWPORT);
    stack.over_the_files();
    assert_eq!(stack.stands(), (vec![12], vec![], back_to("Page 11")));
    stack.presses("dock.back");
    assert_eq!(stack.stands(), (vec![11], vec![12], back_to("Page 10")));

    stack.harness.resize(WIDE);
    stack.harness.settle();
    assert_eq!(stack.stands(), (vec![11], vec![], back_to("Page 10")));
    let saved = stack.layout.snapshot();
    drop(stack);

    let mut stack = pages_of(WIDE, vec![10, 11], Some(saved));
    assert_eq!(stack.stands(), (vec![11], vec![], back_to("Page 10")));
    stack.presses("dock.tabs.back");
    assert_eq!(stack.stands(), (vec![10], vec![11], back_to("Files")));

    stack.harness.resize(PHONE_VIEWPORT);
    stack.harness.settle();
    stack.presses("dock.back");
    assert_eq!(stack.stands(), (vec![FILES], vec![10], None));
}
