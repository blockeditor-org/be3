use super::*;

/// The cards and rows of the switcher from its top, by the page they are of, with their names.
fn listed(stack: &Stack) -> Vec<(String, String)> {
    let nodes = stack.harness.accessible();
    let mut cards: Vec<_> = nodes
        .iter()
        .filter_map(|node| {
            let id = node.author_id()?;
            let page = id.strip_prefix("dock.switcher.tab.")?;
            let at = stack.harness.rect(stack.harness.find(id)).min;
            let named = (page.to_owned(), node.label()?.to_owned());
            Some(((at.y as i32, at.x as i32), named))
        })
        .collect();
    cards.sort();
    cards.into_iter().map(|(_, named)| named).collect()
}

#[test]
fn the_switcher_lists_the_documents_of_the_tab_shown_then_the_other_tabs() {
    let mut stack = stack();
    stack.harness.resize(PHONE_VIEWPORT);
    for page in [2, 3] {
        stack.whole.update(|whole| whole.push(page));
        stack.change(|stack| stack.open.update(|open| open.push(page)));
        stack.harness.settle();
    }
    stack.documents();
    let press = |stack: &mut Stack, id: &str| {
        let at = stack.harness.center(stack.harness.find(id));
        stack.harness.click(at);
        stack.harness.settle();
    };
    let entry = |page: &str, name: &str| (page.to_owned(), name.to_owned());
    press(&mut stack, "dock.switch");
    assert_eq!(
        listed(&stack),
        [
            entry("10", "Page 10"),
            entry("11", "Page 11"),
            entry("12", "Page 12"),
            entry("3", "Page 3"),
            entry("2", "Page 2"),
            entry("1", "Files"),
        ]
    );
    press(&mut stack, "dock.switcher.tab.2");
    assert_eq!(stack.left(2), Some(0.0));

    press(&mut stack, "dock.switch");
    assert_eq!(
        listed(&stack)[..3],
        [
            entry("2", "Page 2"),
            entry("11", "Page 11 +2"),
            entry("3", "Page 3"),
        ]
    );
    press(&mut stack, "dock.switcher.tab.11");
    assert_eq!(stack.left(11), Some(0.0), "a tab shows what it showed");
}
