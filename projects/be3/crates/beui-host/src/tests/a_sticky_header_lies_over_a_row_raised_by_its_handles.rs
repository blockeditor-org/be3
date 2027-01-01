use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn a_sticky_header_lies_over_a_row_raised_by_its_handles() {
    let _root = crate::reactive::RootScope::new();
    let (header, held, last) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem sticky=Sticky::Start>
                    <Text @node_ref=&header>"Header"</Text>
                </ListItem>
                <Text @node_ref=&held>"Selected"</Text>
                <Text @node_ref=&last>"Last"</Text>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let document = harness.document_mut();
    let text = document.texts_within(held.get())[0];
    let handles = vec![(0, crate::CaretHandle::Start, Color32::WHITE.into())];
    document.set_text_selection_handles(text, handles);
    harness.frame(Vec::new());
    let document = harness.document();
    let order = |node: NodeRef| document.paint_order(node.get());
    assert!(order(last) < order(held), "handles lie over the row below");
    assert!(order(held) < order(header), "and under what sticks");
}
