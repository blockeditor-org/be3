use super::*;
use crate::dock::{DockAlign, DockBarPlacement, DockEdge};

#[test]
fn a_joined_docks_bar_drops_on_any_edge_of_the_whole_dock() {
    let _root = crate::reactive::RootScope::new();
    let (document, LayeredDock { outer, .. }) = layered_dock(None);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let bar = harness.rect(harness.find("bar.middle"));
    let whole = layer_panes(&harness, &[10, 20, 21]);
    assert!(
        (bar.center().x - whole.center().x).abs() < 2.0 && bar.top() < whole.top(),
        "the middle layer's bar starts over the middle of its dock's top, where its tabs are: {bar:?} in {whole:?}"
    );

    for edge in [
        DockEdge::Bottom,
        DockEdge::Left,
        DockEdge::Right,
        DockEdge::Top,
    ] {
        let whole = layer_panes(&harness, &[10, 20, 21]);
        let grip = grip_of(&harness, "bar.middle");
        harness.drag_and_rest(grip, inside(edge, whole));
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let whole = layer_panes(&harness, &[10, 20, 21]);
        let bar = harness.rect(harness.find("bar.middle"));
        assert!(
            outside(edge, bar, whole),
            "dropped at the {edge:?} edge, the bar docks beside all of its dock: {bar:?} by {whole:?}"
        );
        assert_eq!(
            middle_bar(&outer),
            Some(DockBarPlacement::Beside(edge, DockAlign::Center))
        );
    }

    // On a pane of the dock joined in its own it doesn't dock: it goes over its own dock's edge.
    let lower = harness.rect(harness.find("content.21"));
    let grip = grip_of(&harness, "bar.middle");
    harness.drag_and_rest(grip, inside(DockEdge::Top, lower));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let bar = harness.rect(harness.find("bar.middle"));
    let lower = harness.rect(harness.find("content.21"));
    assert!(
        !along(DockEdge::Top, bar, lower),
        "it is no bar of the pane it was let go over: {bar:?} by {lower:?}"
    );
}
