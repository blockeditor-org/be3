use super::*;

/// A page is given the keyboard before it is whole, and a field beside it is pressed and left again
/// meanwhile: the page takes nothing late.
#[test]
fn a_field_left_while_a_pane_shows_what_it_left_takes_the_keyboard_from_what_was_given_it() {
    let mut pages = pages(vec2(1200.0, 600.0));
    pages.open(3, true);
    let tab = pages.harness.center(pages.harness.find("dock.tab.3"));
    pages.harness.drag(tab, pos2(1190.0, 300.0));
    pages.harness.settle();
    pages.open(2, false);
    pages.change(|pages| pages.layout.show(&FILES));
    press_tab(&mut pages, 2);
    let field = pages.harness.center(pages.harness.find("field.3"));
    pages.harness.click(field);
    pages.harness.type_text("a");
    assert_eq!(holds(&pages, 3), "a");
    pages.harness.document_mut().blur();
    pages.harness.type_text("b");
    pages.change(|pages| pages.whole.update(|whole| whole.push(2)));
    pages.harness.settle();
    pages.harness.type_text("c");
    assert_eq!([1, 2, 3].map(|id| holds(&pages, id)), ["", "", "a"]);
}
