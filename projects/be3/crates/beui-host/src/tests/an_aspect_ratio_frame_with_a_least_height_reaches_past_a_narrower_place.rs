use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::{Align, Extent};

#[test]
fn an_aspect_ratio_frame_with_a_least_height_reaches_past_a_narrower_place() {
    let _root = crate::reactive::RootScope::new();
    let strip = NodeRef::new();
    let inside = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0 align=Align::Start>
                <Frame @node_ref={&strip} width={Extent::at_most(1000.0)}>
                    <Frame height={Extent::at_least(20.0)} aspect_ratio=100.0>
                        <Frame @node_ref={&inside} />
                    </Frame>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 300.0));
    harness.frame(Vec::new());

    let strip = harness.rect(strip.get());
    let inside = harness.rect(inside.get());
    assert_eq!(strip.size(), Vec2::new(400.0, 20.0));
    assert_eq!(inside.size(), Vec2::new(2000.0, 20.0));
    assert_eq!(inside.center(), strip.center());
}
