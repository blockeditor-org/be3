use super::*;

#[test]
fn what_a_pane_showed_stays_for_no_more_than_a_moment_however_many_tabs_go_by() {
    let mut pages = pages(vec2(900.0, 600.0));
    let grace = unstyled::settle::LOADING_GRACE;
    pages.open(2, false);
    pages.harness.advance(grace * 2 / 3);
    pages.open(3, false);
    assert_eq!(pages.shown(), [3, 1], "the page last seen whole");
    pages.harness.advance(grace / 2);
    pages.harness.settle();
    assert_eq!(pages.shown(), [3]);
}
