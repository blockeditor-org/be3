use super::*;
use crate::dock::{DockAlign, DockBarPlacement, DockEdge};

/// Carried straight from the place it would land in at one edge to another's, a bar glides over
/// from where it was, and is there once let go.
#[test]
fn a_carried_bar_glides_from_edge_to_edge() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = bar_dock(
        DockBarPlacement::Over(DockEdge::Top, DockAlign::Center),
        false,
    );
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let body = harness.rect(harness.find("content.1"));
    let grip = harness.center(harness.find("dock.bar.9.grip"));
    let at = |harness: &Harness| harness.rect(harness.find("bar.9")).min;

    harness.down(grip, PointerButton::Primary);
    harness.hover(grip + vec2(0.0, 20.0));
    harness.hover(pos2(body.left() + 6.0, body.center().y));
    harness.settle();
    let left = at(&harness);
    let to = pos2(body.right() - 6.0, body.center().y);
    harness.hover(to);
    harness.frame(Vec::new());
    let leaving = at(&harness);
    harness.settle();
    let right = at(&harness);
    assert!(right.x - left.x > 200.0, "from {left:?} to {right:?}");
    assert!(
        leaving.x - left.x < (right.x - left.x) / 2.0,
        "it sets out from {left:?}, not from {leaving:?}"
    );

    harness.pause(Duration::from_millis(200));
    harness.up(to, PointerButton::Primary);
    harness.frame(Vec::new());
    assert_eq!(at(&harness), right, "let go, it stays where it was shown");
    let placed = dock.layout.bar_placement(&9).expect("it is placed");
    assert_eq!(placed.edge(), DockEdge::Right);
}
