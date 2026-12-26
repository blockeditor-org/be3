use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn tab_builds_the_virtual_rows_beyond_the_ones_in_view() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Offset @node_ref=&scroll>
                        <VirtualList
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
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let shown = (VIEWPORT.y / VIRTUAL_ITEM_HEIGHT) as usize;
    let rows = shown * 2;
    for row in 0..rows {
        harness.key(Key::Tab, Modifiers::NONE);
        let focused = harness
            .document()
            .input()
            .focused()
            .expect("Tab reaches every row");
        assert!(
            find_text(
                harness.document(),
                focused,
                &format!("Row {row}"),
                Match::Exact
            )
            .is_some(),
            "Tab number {} lands on row {row}",
            row + 1
        );
    }
    harness.settle();
    assert_eq!(
        harness.document().scroll_offset(scroll),
        rows as f32 * VIRTUAL_ITEM_HEIGHT - VIEWPORT.y
    );

    harness.document_mut().update_focus(None);
    harness.key(Key::Tab, Modifiers::SHIFT);
    harness.settle();
    let last = harness
        .document()
        .input()
        .focused()
        .expect("Shift+Tab reaches the last row");
    assert!(
        find_text(
            harness.document(),
            last,
            &format!("Row {}", VIRTUAL_ITEM_COUNT - 1),
            Match::Exact
        )
        .is_some()
    );
    assert_eq!(
        harness.document().scroll_offset(scroll),
        VIRTUAL_ITEM_COUNT as f32 * VIRTUAL_ITEM_HEIGHT - VIEWPORT.y
    );
}
