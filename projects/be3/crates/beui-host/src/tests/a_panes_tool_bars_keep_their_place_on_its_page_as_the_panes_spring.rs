use super::*;
use crate::dock::{DockAlign, DockBarPlacement, DockEdge};

/// A tool bar docked to a pane or floating over it is part of what the pane shows: as a carried tab
/// parts the panes and as they spring to where its drop leaves them, bar and page lie as they did
/// or as they come to, never at a size between.
#[test]
fn a_panes_tool_bars_keep_their_place_on_its_page_as_the_panes_spring() {
    let _root = crate::reactive::RootScope::new();
    for placement in [
        DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Start),
        DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center),
    ] {
        let (document, _dock) = bar_dock(placement, false);
        let mut harness = Harness::sized(document, WIDE_VIEWPORT);
        harness.settle();
        let root = harness.document().root().expect("the dock was built");
        let lies = |harness: &Harness| {
            let page = harness.rect(harness.find("content.1"));
            let bar = harness.rect(harness.find("bar.9"));
            (page.size(), bar.translate(-page.min.to_vec2()))
        };
        let before = lies(&harness);
        let page = harness.rect(harness.find("content.1"));
        let from = harness.center(dock_tab(harness.document(), root, "Side"));
        harness.down(from, PointerButton::Primary);
        harness.frame(vec![Input::PointerMoved(from + vec2(10.0, 0.0))]);
        let over = pos2(page.right() - 40.0, page.center().y);
        for _ in 0..30 {
            harness.frame(vec![Input::PointerMoved(over)]);
            assert_eq!(lies(&harness), before, "{placement:?} as the panes part");
        }
        harness.up(over, PointerButton::Primary);
        let mut seen = vec![lies(&harness)];
        for _ in 0..60 {
            harness.frame(Vec::new());
            let now = lies(&harness);
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        harness.settle();
        assert_eq!(seen.last(), Some(&lies(&harness)));
        assert!(
            seen.len() <= 2,
            "{placement:?} at once where it comes to rest: {seen:?}"
        );
    }
}
