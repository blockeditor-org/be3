use super::*;

#[test]
fn a_tab_closed_or_moved_away_is_no_longer_shown_by_the_pane_it_left() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, true);
    pages.open(3, false);
    assert_eq!(pages.shown(), [3, 2]);
    pages.change(|pages| pages.open.update(|open| open.retain(|id| *id != 2)));
    assert_eq!(pages.shown(), [3]);

    pages.open(4, true);
    pages.open(5, false);
    assert_eq!(pages.shown(), [5, 4]);
    let tab = pages.harness.center(pages.harness.find("dock.tab.4"));
    pages.harness.drag(tab, pos2(895.0, 300.0));
    pages.harness.frame(Vec::new());
    let (four, five) = (pages.left(4), pages.left(5));
    assert!(
        four > five && five == Some(0.0),
        "side by side, {four:?} {five:?}"
    );
}
