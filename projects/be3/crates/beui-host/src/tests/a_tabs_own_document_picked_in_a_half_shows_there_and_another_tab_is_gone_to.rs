use super::*;

fn click(stack: &mut Stack, id: &str) {
    let at = stack.harness.center(stack.harness.find(id));
    stack.harness.click(at);
}

fn top(stack: &Stack, id: u64) -> f32 {
    let page = stack.harness.find(&format!("content.{id}"));
    stack.harness.rect(page).top()
}

#[test]
fn a_tabs_own_document_picked_in_a_half_shows_there_and_another_tab_is_gone_to() {
    let mut stack = pages(PHONE_VIEWPORT);
    stack.open(2, true);
    stack.harness.settle();
    // 10 and 12 are beside each other in their tab, with 11 behind 10.
    stack.opens_beside(10..13);
    for id in ["dock.switch", "dock.switcher.menu.10"] {
        click(&mut stack, id);
        stack.harness.settle();
    }
    click(&mut stack, "dock.switcher.menu.10.dock.put-beside");
    assert!(
        top(&stack, 10) > PHONE_VIEWPORT.y * 0.75,
        "it comes in from the end, and what was there gives way to it: {}",
        top(&stack, 10)
    );
    stack.harness.settle();
    assert!(top(&stack, 12) < top(&stack, 10));

    // The half below has the focus, but the switcher is opened from the title of the one above.
    let titles = stack.harness.document().find_test_ids("dock.switch");
    let titles = titles.into_iter().map(|title| stack.harness.center(title));
    let title = titles.min_by(|a, b| a.y.total_cmp(&b.y));
    let title = title.expect("each half has its title");
    for (picked, above, below) in [(11, 11, 10), (10, 10, 11)] {
        stack.harness.click(title);
        stack.harness.settle();
        click(&mut stack, &format!("dock.switcher.tab.{picked}"));
        stack.harness.settle();
        assert!(
            top(&stack, above) < top(&stack, below),
            "{above} is above {below}"
        );
    }

    let of = |stack: &Stack| {
        stack.layout.state().with_untracked(|state| {
            state
                .switchable(state.all_tabs())
                .into_iter()
                .map(|tab| state.documents_of(dock::Entry::Tab(tab)).tab)
                .collect::<Vec<_>>()
        })
    };
    let tabs = of(&stack);
    stack.harness.click(title);
    stack.harness.settle();
    click(&mut stack, "dock.switcher.tab.2");
    stack.harness.settle();
    assert_eq!(stack.left(2), Some(0.0));
    assert_eq!(stack.left(10), None, "it shows alone");
    assert_eq!(of(&stack), tabs, "and stays a tab of its own");
}
