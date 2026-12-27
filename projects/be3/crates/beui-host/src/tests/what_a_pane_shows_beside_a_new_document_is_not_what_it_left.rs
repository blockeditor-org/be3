use super::*;

/// A document that another opens beside, in its tab, has not been left: the next tab opens over the
/// two, not over that document alone.
#[test]
fn what_a_pane_shows_beside_a_new_document_is_not_what_it_left() {
    let mut pages = pages(vec2(1200.0, 600.0));
    pages.open(2, true);
    pages.opens_in.set(Some(dock::DockOpensIn::Beside(2)));
    pages.open(3, false);
    let sorted = |pages: &Stack| {
        let mut shown = pages.shown();
        shown.sort_unstable();
        shown
    };
    assert_eq!(sorted(&pages), [2, 3]);

    pages.opens_in.set(None);
    pages.open(4, false);
    assert_eq!(sorted(&pages), [2, 3, 4], "both stay");
}
