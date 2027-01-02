use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::OffsetMove::{Jumps, Puts};

const VIEW: f32 = 100.0;

#[test]
fn a_jump_wins_over_what_is_kept_in_view_in_the_same_update() {
    for order in [[Jumps, Puts], [Puts, Jumps]] {
        let _root = crate::reactive::RootScope::new();
        let (offset, far, near) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
        let document = build_node({
            let (offset, far, near) = (offset.clone(), far.clone(), near.clone());
            move || {
                view! {
                    <Offset @node_ref=&offset>
                        <List spacing=0.0>
                            <Frame height=100.0 />
                            <Frame @node_ref=&near height=20.0 />
                            <Frame height=180.0 />
                            <Frame @node_ref=&far height=20.0 />
                            <Frame height=100.0 />
                        </List>
                    </Offset>
                }
            }
        });
        let (offset, far, near) = (offset.get(), far.get(), near.get());
        let mut harness = Harness::sized(document, vec2(100.0, VIEW));
        harness.frame(Vec::new());
        for how in order {
            let node = if how == Jumps { far } else { near };
            harness.document_mut().reveal(node, None, how);
        }
        let output = harness.frame(Vec::new());
        assert_eq!(harness.document().scroll_offset(offset), 220.0, "{order:?}");
        assert_eq!(pictures(&output), 1, "it shows how it went, {order:?}");
    }
}
