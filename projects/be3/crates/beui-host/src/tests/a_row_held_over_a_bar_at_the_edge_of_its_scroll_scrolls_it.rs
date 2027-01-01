use super::*;
use crate::reactive::*;
use crate::styled::Scroll;
use crate::{HostPlacement, WindowId, WindowPlacement};

/// The bar lies over the foot of the page, where a carried row scrolls the list on.
#[test]
fn a_row_held_over_a_bar_at_the_edge_of_its_scroll_scrolls_it() {
    let _root = RootScope::new();
    let state = ReorderLists::new(vec![(1..=40).collect()]);
    let (page, bar) = (WindowId::next(), WindowId::next());
    let scroll = NodeRef::new();
    let size = vec2(REORDER_COLUMN, 300.0);
    let document = build_node(move || {
        let placed = |name: &str| WindowPlacement::Host(HostPlacement(name.to_owned()));
        view! {
            <Layers>
                <Window id={Some(page)} size placement={placed("page")}>|_: WindowHandle|
                    <Scroll @node_ref=&scroll>{reorder_list(state, 0)}</Scroll>
                </Window>
                <Window
                    id={Some(bar)}
                    size={vec2(REORDER_COLUMN, REORDER_ROW)}
                    placement={placed("bar")}
                >|_: WindowHandle|
                    <Frame />
                </Window>
            </Layers>
        }
    });
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.place_window(page, pos2(100.0, 50.0));
    harness.place_window(bar, pos2(100.0, 50.0 + size.y - REORDER_ROW));
    harness.frame(Vec::new());

    let middle = pos2(REORDER_COLUMN / 2.0, REORDER_ROW / 2.0);
    let press = Input::PointerButton {
        pos: middle,
        button: PointerButton::Primary,
        pressed: true,
    };
    harness.frame_in(page, vec![press]);
    let way = middle + vec2(0.0, REORDER_ROW * 5.0);
    harness.frame_in(page, vec![Input::PointerMoved(way)]);
    harness.frame_in(bar, vec![Input::PointerMoved(middle)]);
    let scrolled = |harness: &Harness| harness.document().scroll_offset(scroll.get());
    let mut before = scrolled(&harness);
    for _ in 0..3 {
        for _ in 0..5 {
            harness.frame_in(bar, Vec::new());
        }
        let now = scrolled(&harness);
        assert!(now > before, "it goes on scrolling: {before}, then {now}");
        before = now;
    }
}
