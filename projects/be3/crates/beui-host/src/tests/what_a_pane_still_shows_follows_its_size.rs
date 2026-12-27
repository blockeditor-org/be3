use super::*;

#[test]
fn what_a_pane_still_shows_follows_its_size() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, true);
    let tab = pages.harness.center(pages.harness.find("dock.tab.2"));
    pages.harness.drag(tab, pos2(895.0, 300.0));
    pages.harness.settle();
    pages.change(|pages| pages.layout.show(&FILES));
    pages.open(3, false);
    let rect = |pages: &Stack, id: u64| {
        pages
            .harness
            .rect(pages.harness.find(&format!("content.{id}")))
    };
    assert_eq!(rect(&pages, 1), rect(&pages, 3), "one over the other");
    let before = rect(&pages, 1);
    let splitter = pos2(before.right() + 0.5, 300.0);
    pages.harness.drag(splitter, splitter + vec2(-90.0, 0.0));
    pages.harness.frame(Vec::new());
    let after = rect(&pages, 1);
    assert!(
        (before.width() - after.width() - 90.0).abs() < 2.0,
        "{before:?} {after:?}"
    );
    assert_eq!(after, rect(&pages, 3));
}
