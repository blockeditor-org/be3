use super::*;

/// Its owner had yet to close it as the layout was saved.
#[test]
fn a_page_gone_back_from_before_a_restart_closes_as_it_is_declared_again() {
    let wide = Vec2::new(1000.0, 700.0);
    let mut stack = pages(wide);
    stack.late.set(vec![12]);
    stack.over_the_files();
    stack.presses("dock.tabs.back");
    let saved = stack.layout.snapshot();
    drop(stack);

    let mut stack = pages_of(wide, vec![10, 11, 12], Some(saved));
    stack.whole.set(vec![10, 11, 12]);
    stack.harness.settle();
    let back = Some("Back to Page 10".to_owned());
    assert_eq!(stack.stands(), (vec![11], vec![12], back));
    assert_eq!(stack.open.get_untracked(), [10, 11]);
}
