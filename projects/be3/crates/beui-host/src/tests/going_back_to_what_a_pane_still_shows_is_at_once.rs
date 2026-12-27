use super::*;

#[test]
fn going_back_to_what_a_pane_still_shows_is_at_once() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, false);
    assert_eq!(pages.shown(), [2, 1]);
    pages.change(|pages| pages.layout.show(&FILES));
    assert_eq!(pages.shown(), [1]);
    assert!(pages.layout.is_shown(&FILES) && !pages.layout.is_shown(&2));
    pages.change(|pages| pages.layout.show(&2));
    assert_eq!(pages.shown(), [2, 1], "and is held again");
}
