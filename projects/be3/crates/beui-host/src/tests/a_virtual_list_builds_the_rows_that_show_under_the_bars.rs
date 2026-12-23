use be_lib_window_system::app::SafeArea;

use super::*;
use crate::primitives::{Frame, VirtualList};
use crate::reactive::*;
use crate::styled::Scroll;

const TOP: f32 = 24.0;
const BOTTOM: f32 = 76.0;
const ROW: f32 = 20.0;

/// The rows of a `VirtualList` are built for all of the window, the strips under its bars too.
#[test]
fn a_virtual_list_builds_the_rows_that_show_under_the_bars() {
    let _root = RootScope::new();
    let rows = NodeRef::new();
    let built = ForEachRef::new();
    let document = build_node(move || {
        view! {
            <Scroll>
                <VirtualList
                    @node_ref=&rows
                    value={(0..500usize).collect::<Vec<_>>()}
                    item_size=ROW
                    handle=built
                >|_: ReadSignal<usize>|
                    <Frame height={ROW} />
                </VirtualList>
            </Scroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.safe_area = SafeArea {
        top: TOP,
        bottom: BOTTOM,
        ..SafeArea::default()
    };
    harness.settle();
    harness.frame(vec![
        Input::PointerMoved(pos2(200.0, 150.0)),
        Input::Scroll(ScrollDelta::Pixels(Vec2::new(0.0, -1000.0))),
    ]);
    harness.settle();
    let top = harness.rect(rows.get()).top();
    for at in [1.0, VIEWPORT.y - 1.0] {
        let row = ((at - top) / ROW) as usize;
        assert!(
            !built.nodes_of(&row).is_empty(),
            "row {row}, at {at}, is built"
        );
    }
}
