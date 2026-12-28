use super::*;

/// Another tab pressed before the first is whole: the keyboard is that one's, not the first's.
#[test]
fn a_second_tab_pressed_while_a_pane_shows_what_it_left_has_the_keyboard_once_seen() {
    let mut pages = pages(vec2(1200.0, 600.0));
    for id in [2, 3] {
        pages.open(id, false);
    }
    pages.change(|pages| pages.layout.show(&FILES));
    press_tab(&mut pages, 2);
    pages.harness.type_text("a");
    press_tab(&mut pages, 3);
    assert_eq!(pages.shown().last(), Some(&1), "the files are still seen");
    pages.harness.type_text("b");
    pages.change(|pages| pages.whole.update(|whole| whole.push(2)));
    pages.harness.type_text("c");
    pages.change(|pages| pages.whole.update(|whole| whole.push(3)));
    pages.harness.type_text("d");
    assert_eq!([1, 2, 3].map(|id| holds(&pages, id)), ["", "", "d"]);
}
