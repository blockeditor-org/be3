use super::*;
use crate::dock::{DockAlign, DockBarPlacement, DockEdge};

/// Dropped in a window of its own, a bar docked later from code is there at once: it does not glide
/// in from where it was last carried.
#[test]
fn a_bar_put_back_after_it_was_dropped_in_a_window_comes_from_nowhere() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = bar_dock(
        DockBarPlacement::Beside(DockEdge::Right, DockAlign::Center),
        false,
    );
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let side = harness.rect(harness.find("content.2"));
    let grip = harness.center(harness.find("dock.bar.9.grip"));
    harness.drag_and_rest(grip, side.center());
    harness.settle();
    let placed = dock.layout.bar_placement(&9).expect("it is placed");
    assert!(placed.is_window(), "{placed:?}");

    let left = DockBarPlacement::Beside(DockEdge::Left, DockAlign::Center);
    dock.layout.place_bar(&9, left);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let shown = harness.rect(harness.find("bar.9"));
    harness.settle();
    assert_eq!(shown, harness.rect(harness.find("bar.9")));
}
