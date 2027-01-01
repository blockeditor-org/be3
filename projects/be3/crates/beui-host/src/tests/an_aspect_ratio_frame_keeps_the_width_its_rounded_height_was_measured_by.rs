use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// 412 by 137⅓ is 137 pixels high, in which a box of the ratio would be 411 wide.
#[test]
fn an_aspect_ratio_frame_keeps_the_width_its_rounded_height_was_measured_by() {
    let _root = crate::reactive::RootScope::new();
    let inside = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Frame width={Extent::at_most(900.0)} aspect_ratio=3.0>
                    <Frame @node_ref=&inside />
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(412.0, 300.0));
    harness.frame(Vec::new());
    assert_eq!(harness.rect(inside.get()).size(), Vec2::new(412.0, 137.0));
}
