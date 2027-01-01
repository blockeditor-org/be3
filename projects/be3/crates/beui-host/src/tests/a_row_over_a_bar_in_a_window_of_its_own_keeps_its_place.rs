use super::*;
use crate::reactive::*;
use crate::{HostPlacement, WindowId, WindowPlacement};

/// A tool bar in a window of its own lies over a list: a row carried over it stays at its place in the
/// list beneath, while another list in a window of its own still takes it, and keeps it under the
/// same bar.
#[test]
fn a_row_over_a_bar_in_a_window_of_its_own_keeps_its_place() {
    let _root = RootScope::new();
    let state = ReorderLists::new(vec![vec![1, 2, 3, 4], vec![11, 12, 13]]);
    let windows = [(); 3].map(|()| WindowId::next());
    let [page, other, bar] = windows;
    let document = build_node(move || {
        let placed = |name: &str| WindowPlacement::Host(HostPlacement(name.to_owned()));
        let size = vec2(REORDER_COLUMN, 300.0);
        view! {
            <Layers>
                <Window id={Some(page)} size placement={placed("page")}>|_: WindowHandle| {
                    reorder_list(state, 0)
                }</Window>
                <Window id={Some(other)} size placement={placed("other")}>|_: WindowHandle| {
                    reorder_list(state, 1)
                }</Window>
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
    let (page_at, other_at) = (pos2(100.0, 50.0), pos2(400.0, 50.0));
    // Over the third row of a list.
    let down = vec2(0.0, REORDER_ROW * 2.0);
    harness.place_window(page, page_at);
    harness.place_window(other, other_at);
    harness.place_window(bar, page_at + down);
    harness.frame(Vec::new());

    let middle = pos2(REORDER_COLUMN / 2.0, REORDER_ROW / 2.0);
    let button = |pressed| Input::PointerButton {
        pos: middle,
        button: PointerButton::Primary,
        pressed,
    };
    let order = |harness: &Harness, rows: &[u32]| {
        let mut rows = rows.to_vec();
        rows.sort_by(|a, b| {
            let top = |row: &u32| top_of(harness, &format!("row.{row}"));
            top(a).total_cmp(&top(b))
        });
        rows
    };
    let carry = |harness: &mut Harness| {
        harness.frame_in(page, vec![button(true)]);
        let way = middle + vec2(0.0, REORDER_ROW);
        harness.frame_in(page, vec![Input::PointerMoved(way)]);
        harness.frame_in(bar, vec![Input::PointerMoved(middle)]);
        harness.settle();
    };

    carry(&mut harness);
    assert_eq!(order(&harness, &[1, 2, 3, 4]), [2, 3, 1, 4], "over the bar");
    harness.frame_in(bar, vec![button(false)]);
    harness.settle();
    assert_eq!(state.list(0), [2, 3, 1, 4], "and let go of there");

    // Into the other window, and under the bar there.
    carry(&mut harness);
    harness.frame_in(other, vec![Input::PointerMoved(middle)]);
    harness.place_window(bar, other_at + down);
    harness.frame_in(bar, vec![Input::PointerMoved(middle)]);
    harness.frame_in(bar, vec![button(false)]);
    harness.settle();
    assert_eq!(state.list(0), [3, 1, 4]);
    assert_eq!(state.list(1), [11, 12, 2, 13]);
}
