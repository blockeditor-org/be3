use super::*;

/// On a phone, a page that opens over the files as they are typed in.
#[test]
fn what_is_typed_on_a_phone_before_a_page_is_seen_reaches_neither_it_nor_the_one_it_covers() {
    let mut pages = stack();
    let field = pages.harness.center(pages.harness.find("field.1"));
    pages.harness.click(field);
    pages.harness.type_text("a");
    pages.open(2, false);
    pages.harness.type_text("b");
    assert_eq!([1, 2].map(|id| holds(&pages, id)), ["a", ""]);
    pages.change(|pages| pages.whole.update(|whole| whole.push(2)));
    pages.harness.settle();
    pages.harness.type_text("c");
    assert_eq!([1, 2].map(|id| holds(&pages, id)), ["a", "c"]);
}
