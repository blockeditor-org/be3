use super::*;

/// The page taking the pane has the keyboard from the first letter it is seen with, and none before.
#[test]
fn what_is_typed_while_a_pane_shows_what_it_left_reaches_neither_page() {
    let mut pages = pages(vec2(1200.0, 600.0));
    pages.open(2, false);
    assert_eq!(typed_across(pages, 2), ["a", "d", ""]);

    // A group with one page that is slow, whose other one has its field at once.
    let mut pages = self::pages(vec2(1200.0, 600.0));
    pages.open(2, true);
    pages.opens_in.set(Some(dock::DockOpensIn::Beside(2)));
    pages.open(3, false);
    assert_eq!(typed_across(pages, 3), ["a", "", "d"]);
}
