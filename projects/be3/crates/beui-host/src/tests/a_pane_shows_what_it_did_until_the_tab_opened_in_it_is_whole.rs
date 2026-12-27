use super::*;

/// Nothing slides in a pane: the page left lies over the one that opens, taking no press, until
/// that one is whole or a moment passed.
#[test]
fn a_pane_shows_what_it_did_until_the_tab_opened_in_it_is_whole() {
    let mut pages = pages(vec2(900.0, 600.0));
    assert_eq!(pages.shown(), [1]);

    pages.change(|pages| pages.open.update(|open| open.push(2)));
    assert_eq!(pages.shown(), [2, 1], "the files over the page that opens");
    assert!(pages.layout.is_shown(&FILES), "a joined editor draws on");
    pages.harness.click(pos2(400.0, 300.0));
    assert_eq!(pages.pressed.get_untracked(), 0);
    pages.change(|pages| pages.whole.update(|whole| whole.push(2)));
    assert_eq!(pages.shown(), [2]);
    assert!(!pages.layout.is_shown(&FILES));
    pages.harness.click(pos2(400.0, 300.0));
    assert_eq!(pages.pressed.get_untracked(), 1);

    pages.change(|pages| pages.whole.update(|whole| whole.push(3)));
    pages.change(|pages| pages.open.update(|open| open.push(3)));
    assert_eq!(pages.shown(), [3], "one that is whole at once");

    pages.change(|pages| pages.open.update(|open| open.push(4)));
    assert_eq!(pages.shown(), [4, 3]);
    pages.harness.advance(unstyled::settle::LOADING_GRACE);
    pages.harness.settle();
    assert_eq!(pages.shown(), [4], "it says itself what it waits for");
    pages.change(|pages| pages.whole.update(|whole| whole.push(4)));
    assert_eq!(pages.shown(), [4]);
}
