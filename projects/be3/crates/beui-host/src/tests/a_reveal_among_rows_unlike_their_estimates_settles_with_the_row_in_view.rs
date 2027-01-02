use super::*;
use crate::primitives::*;
use crate::reactive::*;

const VIEW: f32 = 300.0;
const ROWS: usize = 600;

fn height(index: usize) -> f32 {
    16.0 + ((index * 37) % 11) as f32 * 18.0
}

/// Goes back to a focused row from far off, over rows not measured yet, and to a part of the list
/// by its place among the estimates. What is measured on the way moves no row that is shown, so it
/// settles in the layouts `VirtualListNode::realize` counts.
#[test]
fn a_reveal_among_rows_unlike_their_estimates_settles_with_the_row_in_view() {
    for target in (25..ROWS).step_by(25) {
        let _root = crate::reactive::RootScope::new();
        let (scroll, list) = (NodeRef::new(), NodeRef::new());
        let document = build_node({
            let (scroll, list) = (scroll.clone(), list.clone());
            move || {
                view! {
                    <PlainScroll @node_ref=&scroll>
                        <VirtualList
                            @node_ref=&list
                            value={indices(ROWS)}
                            item_size=20.0
                        >|index: ReadSignal<usize>| {
                            let tall = create_memo(move || height(index.get()));
                            view! {
                                <Interactive focusable=true>
                                    <Frame height={tall}>
                                        <Frame />
                                    </Frame>
                                </Interactive>
                            }
                        }</VirtualList>
                    </PlainScroll>
                }
            }
        });
        let (scroll, list) = (scroll.get(), list.get());
        let mut harness = Harness::sized(document, vec2(200.0, VIEW));
        harness.frame(Vec::new());
        let content = harness.rect(list).height();
        harness
            .document_mut()
            .set_scroll_offset(scroll, content * target as f32 / ROWS as f32);
        harness.frame(Vec::new());
        harness.click(pos2(100.0, 1.0));
        let focused = harness.document().input().focused();
        let focused = focused.expect("a press focuses the row at the top");
        harness.document_mut().set_scroll_offset(scroll, 0.0);
        harness.frame(Vec::new());

        harness
            .document_mut()
            .reveal(focused, None, beui::OffsetMove::Jumps);
        harness.frame(Vec::new());
        let passes = harness.document().performance().latest().layout_passes;
        assert!(passes <= 5, "row {target} took {passes} layouts");
        let rect = harness.rect(focused);
        assert!(
            rect.top() >= -0.01 && rect.bottom() <= VIEW + 0.01,
            "row {target} is at {rect:?}"
        );

        let at = (ROWS - target) as f32 / ROWS as f32;
        let part = Rect::from_min_max(pos2(0.0, at), pos2(1.0, at + 1.0 / ROWS as f32));
        harness
            .document_mut()
            .reveal(list, Some(part), beui::OffsetMove::Jumps);
        harness.frame(Vec::new());
        let passes = harness.document().performance().latest().layout_passes;
        assert!(passes <= 5, "the part at {at} took {passes} layouts");
    }
}
