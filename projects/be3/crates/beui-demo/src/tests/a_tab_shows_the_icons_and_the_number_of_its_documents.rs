use super::*;

/// Puts `page` in the tab beside it by dropping it on the middle of `over`.
fn put(test: &mut DocumentTest, page: Page, over: Pos2) {
    let close = format!("dock.tab.{}.close", tab(page));
    let from = test.rect_of(&close).center() - Vec2::new(50.0, 0.0);
    drop_bar(test, from, over);
    test.frame(Vec::new());
    test.settle();
}

#[test]
fn a_tab_shows_the_icons_and_the_number_of_its_documents() {
    let mut test = demo(WIDE);
    for page in [Page::Buttons, Page::Text, Page::Overlays, Page::RichText] {
        open_beside(&mut test, page);
    }
    let left = WIDE.x * (1.0 - PAGE_SHARE);
    let middle = pos2((left + WIDE.x) / 2.0, WIDE.y * 0.65);
    let titled = |test: &DocumentTest, title: &str| {
        let root = test.document().root().expect("the demo built a root");
        showing(test.document(), root, title)
    };

    open_beside(&mut test, Page::Text);
    put(&mut test, Page::Buttons, middle);
    assert_eq!(titled(&test, "Buttons +1"), 1, "named after the one shown");
    test.snapshot("docking_a_tab_of_two_documents");

    for page in [Page::Overlays, Page::RichText, Page::Docking] {
        put(&mut test, page, middle);
    }
    assert_eq!(titled(&test, "Docking +4"), 1, "one tab holds all five");
    test.snapshot("docking_a_tab_of_five_documents");

    let below = pos2(middle.x, WIDE.y - 30.0);
    put(&mut test, Page::Buttons, below);
    assert_eq!(titled(&test, "Buttons +4"), 1, "split inside its tab");
    test.snapshot("docking_a_tab_with_a_split_in_it");
}
