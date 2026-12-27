use super::*;
use crate::dock::{DockAlign, DockBarPlacement, DockEdge};

/// While a carried tab parts the panes, a pane's page stays as large as it was, clipped, and its
/// tool bars go with the pane's edge, laid out at once for the length they have where the pane comes
/// to rest: whole and in sight there, and no other after the drop.
#[test]
fn a_panes_tool_bars_are_whole_at_its_edge_while_a_tab_is_carried() {
    let _root = crate::reactive::RootScope::new();
    let aligned = [DockAlign::Center, DockAlign::End];
    let placements = (aligned.into_iter()).flat_map(|align| {
        [
            DockBarPlacement::Beside(DockEdge::Bottom, align),
            DockBarPlacement::Over(DockEdge::Bottom, align),
        ]
    });
    for placement in placements {
        for below in [false, true] {
            let case = format!("{placement:?} below: {below}");
            carries(placement, below, &case);
        }
    }
}

fn carries(placement: DockBarPlacement, below: bool, case: &str) {
    let (document, _dock) = bar_dock(placement, false);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let root = harness.document().root().expect("the dock was built");
    let page = harness.rect(harness.find("content.1"));
    let was = harness.rect(harness.find("bar.9"));
    let from = harness.center(dock_tab(harness.document(), root, "Side"));
    harness.down(from, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(from + vec2(10.0, 0.0))]);
    let over = match below {
        true => pos2(page.center().x, page.bottom() - 10.0),
        false => pos2(page.right() - 10.0, page.center().y),
    };
    let mut lengths = vec![was.size()];
    let mut note = |bar: Rect| {
        if lengths.last() != Some(&bar.size()) {
            lengths.push(bar.size());
        }
    };
    for _ in 0..45 {
        harness.frame(vec![Input::PointerMoved(over)]);
        let held = harness.rect(harness.find("content.1"));
        assert_eq!(held.size(), page.size(), "{case}: the page as it was");
        note(harness.rect(harness.find("bar.9")));
    }
    let carried = harness.rect(harness.find("bar.9"));
    let opening = harness.rect(harness.find("dock.drop"));
    assert!(
        !carried.shrink(0.5).intersects(opening) && carried.left() >= page.left(),
        "{case}: whole beside {opening:?}: {carried:?}"
    );
    harness.up(over, PointerButton::Primary);
    for _ in 0..45 {
        harness.frame(Vec::new());
        note(harness.rect(harness.find("bar.9")));
    }
    harness.settle();
    let rests = harness.rect(harness.find("bar.9"));
    assert_eq!(rests, carried, "{case}: where it was as it was carried");
    assert!(lengths.len() <= 2, "{case}: laid out once: {lengths:?}");
}
