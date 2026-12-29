use super::*;

/// The files have the keyboard as a tab beside them, yet to be whole, is carried out of their pane:
/// it goes on with the tab, which takes it as its page is seen.
#[test]
fn a_tab_carried_into_a_pane_of_its_own_takes_the_keyboard_with_it() {
    let mut pages = pages(vec2(1200.0, 600.0));
    pages.open(2, false);
    pages.change(|pages| pages.layout.show(&FILES));
    press_tab(&mut pages, 2);
    pages.harness.type_text("a");
    let tab = pages.harness.center(pages.harness.find("dock.tab.2"));
    pages.harness.drag(tab, pos2(1190.0, 300.0));
    pages.harness.settle();
    assert_eq!([1, 2].map(|id| holds(&pages, id)), ["", ""]);
    assert!(pages.left(2).is_some_and(|left| left > 500.0));
    pages.change(|pages| pages.whole.update(|whole| whole.push(2)));
    pages.harness.type_text("b");
    assert_eq!([1, 2].map(|id| holds(&pages, id)), ["", "b"]);
}
