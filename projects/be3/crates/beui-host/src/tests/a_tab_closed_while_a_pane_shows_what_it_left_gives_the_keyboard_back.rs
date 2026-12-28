use super::*;

/// The tab pressed closes before it is whole: the pane shows the files again, which take what is
/// typed from then on.
#[test]
fn a_tab_closed_while_a_pane_shows_what_it_left_gives_the_keyboard_back() {
    let mut pages = pages(vec2(1200.0, 600.0));
    pages.open(2, false);
    pages.change(|pages| pages.layout.show(&FILES));
    press_tab(&mut pages, 2);
    pages.harness.type_text("a");
    pages.change(|pages| pages.open.update(Vec::clear));
    pages.harness.settle();
    pages.harness.type_text("b");
    assert_eq!([1, 2].map(|id| holds(&pages, id)), ["b", ""]);
}
