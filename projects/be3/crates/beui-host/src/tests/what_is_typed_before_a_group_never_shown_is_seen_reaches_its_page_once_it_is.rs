use super::*;

/// A tab of two pages, neither shown since the start, the second of which is slow: pressed, it is given
/// the keyboard before it has a page to take it.
#[test]
fn what_is_typed_before_a_group_never_shown_is_seen_reaches_its_page_once_it_is() {
    let size = vec2(1200.0, 600.0);
    let mut before = pages(size);
    before.open(2, true);
    before.opens_in.set(Some(dock::DockOpensIn::Beside(2)));
    before.open(3, true);
    before.change(|pages| pages.layout.show(&FILES));
    let pages = pages_of(size, vec![2, 3], Some(before.layout.snapshot()));
    pages.whole.update(|whole| whole.push(2));
    let document = pages.harness.document();
    for page in ["content.2", "content.3"] {
        assert!(document.find_test_id(page).is_none(), "{page} was shown");
    }
    assert_eq!(typed_across(pages, 3), ["a", "", "d"]);
}
