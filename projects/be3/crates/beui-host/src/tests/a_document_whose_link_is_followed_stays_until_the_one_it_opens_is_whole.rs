use super::*;

/// The first link followed in a tab puts it in a group with the document opened, which shows under
/// a strip of its own: the document left stays as it was, until the other is whole.
#[test]
fn a_document_whose_link_is_followed_stays_until_the_one_it_opens_is_whole() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, true);
    assert_eq!(pages.shown(), [2]);
    let place = pages.harness.rect(pages.harness.find("content.2"));

    pages.opens_in.set(Some(dock::DockOpensIn::After(2)));
    pages.open(3, false);
    assert_eq!(pages.shown(), [3, 2], "the one left over the one opened");
    assert_eq!(pages.harness.rect(pages.harness.find("content.2")), place);
    pages.change(|pages| pages.whole.update(|whole| whole.push(3)));
    assert_eq!(pages.shown(), [3]);

    pages.open(4, false);
    assert_eq!(pages.shown(), [4, 3], "a further one, under the same strip");
    pages.change(|pages| pages.layout.show(&3));
    assert_eq!(pages.shown(), [3]);
}
