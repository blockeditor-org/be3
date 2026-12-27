use super::*;

#[test]
fn a_group_a_pane_leaves_stays_as_it_is_until_the_next_tab_is_whole() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, true);
    pages.open(3, true);
    pages.change(|pages| pages.layout.show(&2));
    let tab = pages.harness.center(pages.harness.find("dock.tab.3"));
    pages.harness.drag(tab, pos2(450.0, 330.0));
    pages.harness.settle();
    assert_eq!(pages.shown(), [3]);
    let place = pages.harness.rect(pages.harness.find("content.3"));
    pages.change(|pages| pages.layout.show(&FILES));
    assert_eq!(pages.shown(), [1]);
    pages.change(|pages| pages.layout.show(&3));

    let strip = pages.harness.find("dock.tab.3");
    pages.open(4, false);
    assert_eq!(pages.shown(), [4, 3]);
    assert_eq!(pages.harness.find("dock.tab.3"), strip, "not built again");
    assert_eq!(pages.harness.rect(pages.harness.find("content.3")), place);
    assert!(pages.layout.is_shown(&3));
    pages.change(|pages| pages.whole.update(|whole| whole.push(4)));
    assert_eq!(pages.shown(), [4]);
    assert!(!pages.layout.is_shown(&3));
}
