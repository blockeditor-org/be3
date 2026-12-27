use super::*;
use crate::reactive::*;
use std::cell::Cell;
use std::rc::Rc;

/// The row a smaller window no longer shows is still built, but not laid out, when it is revealed.
#[test]
fn a_row_revealed_as_its_list_shrinks_past_it_is_shown() {
    let revealed = Rc::new(Cell::new(None));
    let document = build_node({
        let revealed = revealed.clone();
        move || {
            view! {
                <PlainScroll>
                    <VirtualList value={indices(40)} item_size=50.0>|index: ReadSignal<usize>| {
                        let row = view! {
                            <Interactive>
                                <Frame height=50.0>
                                    <Frame />
                                </Frame>
                            </Interactive>
                        };
                        if index.get_untracked() == 5 {
                            revealed.set(Some(row));
                        }
                        row
                    }</VirtualList>
                </PlainScroll>
            }
        }
    });
    let mut harness = Harness::sized(document, vec2(200.0, 300.0));
    harness.frame(Vec::new());
    harness.resize(vec2(200.0, 170.0));
    harness.frame(Vec::new());

    let row = revealed.get().expect("the sixth row was built");
    harness.document_mut().reveal_node(row);
    harness.frame(Vec::new());
    let rect = harness.rect(row);
    assert!(
        rect.top() >= -0.01 && rect.bottom() <= 170.01,
        "the row is at {rect:?}"
    );
}
