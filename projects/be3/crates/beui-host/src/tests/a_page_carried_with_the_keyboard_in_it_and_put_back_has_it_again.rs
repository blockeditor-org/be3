use super::*;

/// The page typed in is carried over the side of the files' pane and on to its middle, and put back with
/// Escape: what is typed next goes on where it was, though the program changed the dock meanwhile.
#[test]
fn a_page_carried_with_the_keyboard_in_it_and_put_back_has_it_again() {
    let mut pages = pages(vec2(1200.0, 600.0));
    pages.open(2, true);
    let tab = pages.harness.center(pages.harness.find("dock.tab.2"));
    pages.harness.drag(tab, pos2(1190.0, 300.0));
    pages.harness.settle();
    pages
        .harness
        .click(pages.harness.center(pages.harness.find("field.2")));
    pages.harness.type_text("a");
    assert_eq!(holds(&pages, 2), "a");

    let tab = pages.harness.center(pages.harness.find("dock.tab.2"));
    let files = pages.harness.rect(pages.harness.find("content.1"));
    pages.harness.down(tab, PointerButton::Primary);
    for to in [in_from(files, Side::Below, DEEP), files.center()] {
        pages.harness.hover(to);
        pages.harness.settle();
        pages.harness.find("dock.drop");
    }
    pages.change(|pages| pages.layout.show(&2));
    pages.harness.settle();
    pages.harness.key(Key::Escape, Modifiers::NONE);
    pages.harness.settle();
    pages.harness.up(files.center(), PointerButton::Primary);
    pages.harness.settle();
    pages.harness.type_text("b");
    assert_eq!([1, 2].map(|id| holds(&pages, id)), ["", "ab"]);
}
