use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn a_focused_virtual_row_scrolled_out_of_view_keeps_the_focus() {
    let _root = crate::reactive::RootScope::new();
    let (scroll, list) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Offset @node_ref=&scroll>
                        <VirtualList
                            @node_ref=&list
                            value={indices(VIRTUAL_ITEM_COUNT)}
                            item_size=VIRTUAL_ITEM_HEIGHT
                        >|key: ReadSignal<usize>| {
                            let label = create_memo(move || format!("Row {}", key.get()));
                            view! {
                                <Interactive focusable=true>
                                    <Frame height=VIRTUAL_ITEM_HEIGHT>
                                        <Text>{label}</Text>
                                    </Frame>
                                </Interactive>
                            }
                        }</VirtualList>
                    </Offset>
                </ListItem>
            </List>
        }
    });
    let (scroll, list) = (scroll.get(), list.get());
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.key(Key::Tab, Modifiers::NONE);
    let focused = harness
        .document()
        .input()
        .focused()
        .expect("Tab focuses the first row");
    assert!(find_text(harness.document(), focused, "Row 0", Match::Exact).is_some());

    let far = VIRTUAL_ITEM_COUNT as f32 * VIRTUAL_ITEM_HEIGHT / 2.0;
    harness.document_mut().set_scroll_offset(scroll, far);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(harness.document().input().focused(), Some(focused));
    assert!(harness.document().children(list).contains(&focused));
    assert!(find_text(harness.document(), focused, "Row 0", Match::Exact).is_some());

    harness.key(Key::Tab, Modifiers::NONE);
    harness.settle();
    let next = harness
        .document()
        .input()
        .focused()
        .expect("Tab moves to the next row");
    assert!(
        find_text(harness.document(), next, "Row 1", Match::Exact).is_some(),
        "Tab goes to the row after the focused one, not to the rows in view"
    );
    assert_eq!(
        harness.document().scroll_offset(scroll),
        VIRTUAL_ITEM_HEIGHT
    );
    assert!(
        harness
            .document()
            .children(list)
            .into_iter()
            .all(|row| find_text(harness.document(), row, "Row 0", Match::Exact).is_none()),
        "the row the focus left is released once it is out of view"
    );
}
