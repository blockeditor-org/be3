use super::*;

#[test]
fn a_joined_docks_bar_docks_along_the_edge_of_the_whole_dock() {
    let mut test = demo(WIDE);
    open(&mut test, Page::DockBars);
    test.frame(Vec::new());
    test.settle();
    let side = test.rect_of("bars.note");
    let history = test.rect_of("bars.history");
    assert!(
        side.contains(history.center()),
        "joined into the demo's dock, the page's own history bar floats over the right of its whole dock"
    );

    let grip = test.rect_of("bars.history.grip").center();
    drop_bar(&mut test, grip, pos2(side.right() - 6.0, side.center().y));
    test.frame(Vec::new());
    test.settle();
    let side = test.rect_of("bars.note");
    let history = test.rect_of("bars.history");
    assert!(
        history.left() >= side.right(),
        "dropped by the dock's right edge, the bar docks beside all of its panes: {history:?} by {side:?}"
    );
    test.snapshot("a_joined_docks_bar_docked_along_the_right_of_the_whole_dock");
}
