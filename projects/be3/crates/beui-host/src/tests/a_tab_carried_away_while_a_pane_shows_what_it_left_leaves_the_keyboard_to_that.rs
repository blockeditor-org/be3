use super::*;

/// The tab pressed is carried into a pane of its own before it is whole: the pane it was in shows the
/// files again and has the keyboard, as after any tab carried out of it.
#[test]
fn a_tab_carried_away_while_a_pane_shows_what_it_left_leaves_the_keyboard_to_that() {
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
    pages.harness.type_text("b");
    assert_eq!([1, 2].map(|id| holds(&pages, id)), ["b", ""]);
}
