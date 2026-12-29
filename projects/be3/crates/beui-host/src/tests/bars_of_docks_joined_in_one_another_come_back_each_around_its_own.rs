use super::*;
use crate::dock::DockEdge;

/// Each dock saves its own layout alone, and names nothing of the others in it.
#[test]
fn bars_of_docks_joined_in_one_another_come_back_each_around_its_own() {
    let _root = crate::reactive::RootScope::new();
    let (document, layers) = layered_dock(None);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    let settle = |harness: &mut Harness| {
        for _ in 0..3 {
            harness.frame(Vec::new());
        }
    };
    settle(&mut harness);
    for (name, panes) in [("bar.middle", &[10, 20, 21][..]), ("bar.inner", &[20, 21])] {
        let dock = layer_panes(&harness, panes);
        let grip = grip_of(&harness, name);
        harness.drag_and_rest(grip, inside(DockEdge::Bottom, dock));
        settle(&mut harness);
    }
    let around = |harness: &Harness| {
        let rect = |name: &str| harness.rect(harness.find(name));
        let (middle, inner) = (rect("bar.middle"), rect("bar.inner"));
        assert!(
            outside(DockEdge::Bottom, inner, layer_panes(harness, &[20, 21])),
            "the inner dock's bar is below that dock: {inner:?}"
        );
        assert!(
            middle.top() >= inner.bottom() - 1.0,
            "the middle dock's is below both: {middle:?} by {inner:?}"
        );
        [middle, inner]
    };
    let before = around(&harness);

    let saved = [
        layers.outer.snapshot(),
        layers.middle.snapshot(),
        layers.inner.snapshot(),
    ];
    drop(harness);
    let (document, _layers) = layered_dock(Some(saved));
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    settle(&mut harness);
    assert_eq!(around(&harness), before);
}
