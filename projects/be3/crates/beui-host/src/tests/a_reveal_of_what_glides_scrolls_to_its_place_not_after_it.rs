use super::*;
use crate::primitives::{Frame, List};
use crate::reactive::*;

/// What a frame's translation draws away from its place, as a tab gliding home is, is revealed
/// where it is laid out: a scroll that went after it would lose it, and go back and forth.
#[test]
fn a_reveal_of_what_glides_scrolls_to_its_place_not_after_it() {
    let _root = crate::reactive::RootScope::new();
    let translate = create_signal(vec2(0.0, 372.0));
    let rows = [NodeRef::new(), NodeRef::new(), NodeRef::new()];
    let [first, second, third] = rows;
    let asked = create_signal(None::<NodeRef>);
    let document = build_node(move || {
        create_effect(move || {
            if let Some(node) = asked.get() {
                node.get().reveal();
            }
        });
        let row = move |node: NodeRef| {
            view! {
                <Frame translate={translate}>
                    <Frame @node_ref=&node height=74.0 />
                </Frame>
            }
        };
        view! {
            <Frame height=100.0>
                <PlainScroll>
                    <List spacing=0.0>{row(first)}{row(second)}{row(third)}</List>
                </PlainScroll>
            </Frame>
        }
    });
    let mut harness = Harness::sized(document, vec2(200.0, 100.0));
    harness.frame(Vec::new());
    for (node, top) in [(first, 0.0), (second, 26.0), (third, 26.0), (first, 0.0)] {
        translate.set(vec2(0.0, 372.0));
        harness.frame(Vec::new());
        asked.set(Some(node));
        harness.frame(Vec::new());
        translate.set(Vec2::ZERO);
        harness.settle();
        assert_eq!(harness.rect(node.get()).top(), top);
    }
}
