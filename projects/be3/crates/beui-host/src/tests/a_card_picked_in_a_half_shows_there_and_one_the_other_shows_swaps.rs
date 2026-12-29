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
fn a_card_picked_in_a_half_shows_there_and_one_the_other_shows_swaps() {
    let mut stack = pages(PHONE_VIEWPORT);
    for id in [2, 3, 4] {
        stack.open(id, true);
        stack.harness.settle();
    }
    for id in ["dock.switch", "dock.switcher.menu.2"] {
        click(&mut stack, id);
        stack.harness.settle();
    }
    click(&mut stack, "dock.switcher.menu.2.dock.put-beside");
    assert!(
        top(&stack, 2) > PHONE_VIEWPORT.y * 0.75,
        "it comes in from the end, and what was there gives way to it: {}",
        top(&stack, 2)
    );
    stack.harness.settle();
    assert!(top(&stack, 4) < top(&stack, 2));

    // The half below has the focus, but the switcher is opened from the title of the one above.
    let titles = stack.harness.document().find_test_ids("dock.switch");
    let titles = titles.into_iter().map(|title| stack.harness.center(title));
    let title = titles.min_by(|a, b| a.y.total_cmp(&b.y));
    let title = title.expect("each half has its title");
    for (picked, above, below) in [(3, 3, 2), (2, 2, 3)] {
        stack.harness.click(title);
        stack.harness.settle();
        click(&mut stack, &format!("dock.switcher.tab.{picked}"));
        stack.harness.settle();
        assert_eq!(stack.shown().len(), 2);
        assert!(
            top(&stack, above) < top(&stack, below),
            "{above} is above {below}"
        );
    }
}
