use super::*;
use crate::primitives::Overlay;
use crate::primitives::*;
use crate::reactive::*;
use beui::layer::{OverlayAnchor, Placement};

#[test]
fn a_layer_whose_opener_alone_moves_paints_nothing_anew() {
    let _root = crate::reactive::RootScope::new();
    let above = create_signal(60.0_f32);
    let opener = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Frame height=above />
                <Frame @node_ref=&opener width=50.0 height=20.0>
                    <Overlay
                        trigger={opener}
                        anchor=OverlayAnchor::Point(pos2(40.0, 70.0))
                        placement=Placement::BELOW_START
                        open=true
                    >
                        <Frame width=40.0 height=30.0>
                            <Text>"Menu"</Text>
                        </Frame>
                    </Overlay>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    give_layer_space(&mut harness);
    let before = harness.frame(Vec::new()).escaped[0].layer.clone();
    above.set(20.0);
    let frame = harness.frame(Vec::new());
    let after = &frame.escaped[0];
    assert_ne!(after.layer.trigger, before.trigger, "its host is told");
    assert_eq!(after.layer.rect, before.rect);
    assert!(!after.output.changed);
    assert!(after.output.damage.is_empty(), "{:?}", after.output.damage);
}
