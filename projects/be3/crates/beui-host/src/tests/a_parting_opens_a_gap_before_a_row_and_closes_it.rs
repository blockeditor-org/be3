use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{Parting, PartingGap, PartingItem};

#[test]
fn a_parting_opens_a_gap_before_a_row_and_closes_it() {
    let _root = RootScope::new();
    let held = std::rc::Rc::new(std::cell::Cell::new(None::<Parting<u32>>));
    let holding = std::rc::Rc::clone(&held);
    let document = build_node(move || {
        let keys = create_memo(|| vec![1_u32, 2, 3]);
        let parting = Parting::new(
            keys,
            None,
            crate::styled::Movement::Settle.spring(),
            Prop::Static(Direction::Vertical),
        );
        holding.set(Some(parting));
        view! {
            <List spacing=0.0>
                <ForEach value={keys} handle={parting.rows}>|key: u32|
                    <PartingItem parting item=key>
                        <Frame @test_id={format!("row.{key}")} height=REORDER_ROW />
                    </PartingItem>
                </ForEach>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let parting = held.get().expect("the list is built");
    with_reactive_scope(harness.document_mut(), || {
        parting.part(Some(PartingGap {
            before: Some(3),
            size: REORDER_ROW,
        }))
    });
    harness.settle();
    assert_eq!(
        top_of(&harness, "row.3"),
        3.0 * REORDER_ROW,
        "a drag the editor follows itself, such as the host's block drag, opens a gap"
    );
    assert_eq!(
        top_of(&harness, "row.2"),
        REORDER_ROW,
        "before the row it names"
    );
    with_reactive_scope(harness.document_mut(), || parting.part(None));
    harness.settle();
    assert_eq!(
        top_of(&harness, "row.3"),
        2.0 * REORDER_ROW,
        "and the gap closes when it leaves"
    );
}
