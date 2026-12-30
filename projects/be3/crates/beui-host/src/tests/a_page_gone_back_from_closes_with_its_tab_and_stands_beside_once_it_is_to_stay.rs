use super::*;

/// Its owner had yet to close it, as one that saves first does.
#[test]
fn a_page_gone_back_from_closes_with_its_tab_and_stands_beside_once_it_is_to_stay() {
    let behind = || {
        let mut stack = pages(Vec2::new(1000.0, 700.0));
        stack.late.set(vec![12]);
        for (page, opens) in [(10, None), (11, Some(10)), (12, Some(11))] {
            stack.opens_in.set(opens.map(dock::DockOpensIn::Over));
            stack.open(page, true);
            stack.harness.settle();
        }
        stack.presses("dock.tabs.back");
        let back = Some("Back to Page 10".to_owned());
        assert_eq!(stack.stands(), (vec![11], vec![12], back));
        stack
    };
    let tabs = |stack: &Stack| {
        let nodes = stack.harness.accessible();
        let tabs = nodes
            .iter()
            .filter(|node| node.role() == accesskit::Role::Tab);
        tabs.count()
    };

    let mut stack = behind();
    stack.presses("dock.tab.11.close");
    let closed = (vec![FILES], vec![11, 10], None);
    assert_eq!(stack.stands(), closed, "it is asked once");
    assert_eq!(tabs(&stack), 1, "nor is it a tab until then");
    stack.change(|stack| stack.stays.set(vec![12]));
    stack.harness.settle();
    assert_eq!(tabs(&stack), 2, "it is to stay after all");
    stack.closes(12);
    assert_eq!(tabs(&stack), 1);

    let mut stack = behind();
    assert_eq!(tabs(&stack), 2);
    stack.change(|stack| stack.stays.set(vec![12]));
    stack.harness.settle();
    assert_eq!(tabs(&stack), 3);
    assert_eq!(stack.stands().0, [11], "it stands beside");
}
