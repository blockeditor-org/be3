use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::Reorder;
use crate::unstyled::{ReorderEntry, ReorderEntryHandle, ReorderHandle, ReorderMove};

#[test]
fn a_virtual_list_reorders_its_rows_by_key() {
    let _root = RootScope::new();
    let keys = create_signal((0..50_u32).collect::<Vec<_>>());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Offset>
                        <Reorder
                            value={keys}
                            payload={Func::new(|key: u32| Some(key))}
                            preview={|_: u32| view! {
                                <Frame height=REORDER_ROW />
                            }}
                            on_move={move |moved: ReorderMove<u32, u32>| keys.update(|keys| {
                                keys.retain(|key| *key != moved.payload);
                                keys.insert(moved.index, moved.payload);
                            })}
                        >|reorder: ReorderHandle<u32, u32>|
                            <VirtualList
                                value={reorder.order}
                                handle={reorder.rows}
                                item_size=REORDER_ROW
                            >|key: ReadSignal<u32>|
                                <ReorderEntry reorder item={key}>|_: ReorderEntryHandle|
                                    <Frame
                                        @test_id={format!("row.{}", key.get_untracked())}
                                        height=REORDER_ROW
                                    />
                                </ReorderEntry>
                            </VirtualList>
                        </Reorder>
                    </Offset>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let grab = harness.center(harness.find("row.0"));
    harness.down(grab, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(grab + vec2(0.0, 6.0))]);
    harness.frame(vec![Input::PointerMoved(grab + vec2(0.0, 45.0))]);
    harness.settle();
    assert_eq!(
        top_of(&harness, "row.0"),
        45.0,
        "the lifted row follows the pointer"
    );
    assert_eq!(
        top_of(&harness, "row.1"),
        0.0,
        "the rows it passed moved up"
    );
    assert_eq!(top_of(&harness, "row.2"), REORDER_ROW);
    harness.up(grab + vec2(0.0, 45.0), PointerButton::Primary);
    assert_eq!(keys.get_untracked()[..4], [1, 2, 0, 3]);
    harness.settle();
    assert_eq!(top_of(&harness, "row.0"), 2.0 * REORDER_ROW);
}
