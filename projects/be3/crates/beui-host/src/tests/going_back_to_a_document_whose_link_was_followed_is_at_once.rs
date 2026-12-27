use super::*;

#[test]
fn going_back_to_a_document_whose_link_was_followed_is_at_once() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, true);
    pages.opens_in.set(Some(dock::DockOpensIn::After(2)));
    pages.open(3, false);
    assert_eq!(pages.shown(), [3, 2]);
    pages.change(|pages| pages.layout.show(&2));
    assert_eq!(pages.shown(), [2]);
    pages.harness.settle();
    assert_eq!(pages.shown(), [2]);
}
