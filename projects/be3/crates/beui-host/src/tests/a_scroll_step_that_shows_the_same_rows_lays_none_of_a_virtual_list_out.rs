use super::*;
use crate::primitives::Offset;

const ROWS: usize = 60;

fn height(row: usize) -> f32 {
    20.0 + (row % 5) as f32 * 7.0
}

#[test]
fn a_scroll_step_that_shows_the_same_rows_lays_none_of_a_virtual_list_out() {
    let _root = crate::reactive::RootScope::new();
    let (scroll, list) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <Offset @node_ref=&scroll>
                <VirtualList
                    @node_ref=&list
                    value={indices(ROWS)}
                    item_size=34.0
                >|row: ReadSignal<usize>| {
                    view! {
                        <Frame height={create_memo(move || Extent::px(height(row.get())))}>
                            <Frame />
                        </Frame>
                    }
                }</VirtualList>
            </Offset>
        }
    });
    let (scroll, list) = (scroll.get(), list.get());
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let starts: Vec<f32> = (0..=ROWS)
        .map(|row| (0..row).map(height).sum::<f32>())
        .collect();
    let end = starts[ROWS] - VIEWPORT.y;
    let in_view = |offset: f32| -> Vec<(f32, f32)> {
        (0..ROWS)
            .filter(|row| starts[row + 1] > offset && starts[*row] < offset + VIEWPORT.y)
            .map(|row| (starts[row] - offset, height(row)))
            .collect()
    };
    // To the end first, which measures every row.
    let steps = (0..600).map(|step| (step as f32 * 3.0).min(end));
    let back = (0..400).map(|step| (end - step as f32 * 5.0).max(0.0));
    let leaps = (0..200).map(|step| (step * 7919 % end as usize) as f32);
    let mut same = 0;
    let mut was = Vec::new();
    for (step, offset) in steps.chain(back).chain(leaps).enumerate() {
        harness.document_mut().set_scroll_offset(scroll, offset);
        harness.frame(Vec::new());
        let rows = harness.document().children(list);
        let shown: Vec<(f32, f32)> = rows
            .iter()
            .map(|row| harness.document().node_rect(*row).expect("a row is placed"))
            .map(|rect| (rect.top(), rect.height()))
            .collect();
        assert_eq!(shown, in_view(offset), "step {step}, scrolled to {offset}");
        let placed = harness.document().performance().latest().work.placed;
        if step > 0 && rows == was {
            same += 1;
            assert!(
                placed <= 1,
                "step {step} to {offset} placed {placed} nodes, not the scroll alone"
            );
        }
        was = rows;
    }
    assert!(same > 200, "only {same} steps showed the same rows");
}
