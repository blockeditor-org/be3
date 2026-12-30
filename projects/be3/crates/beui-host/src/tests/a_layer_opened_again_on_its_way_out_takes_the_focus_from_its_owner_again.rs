use super::*;
use crate::primitives::{Frame, List};
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::{LayerPolicy, use_overlay_presence};
use beui::layer::{OverlayAnchor, Placement};

#[test]
fn a_layer_opened_again_on_its_way_out_takes_the_focus_from_its_owner_again() {
    let _root = RootScope::new();
    let (open, leaving) = (create_signal(false), create_signal(true));
    let (owner, opener, inside) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <List spacing=8.0>
                <Frame @node_ref=&owner>
                    <Button @node_ref=&opener label="Open" on_click={|| {}} />
                </Frame>
                <beui::unstyled::Overlay
                    anchor={OverlayAnchor::Node(owner)}
                    placement=Placement::BELOW_START
                    policy=LayerPolicy::BlocksParent
                    open={open}
                >|| {
                    let presence = use_overlay_presence().expect("an overlay's content reads its presence");
                    let panel = NodeRef::new();
                    presence.linger_while(create_memo(move || leaving.get()), panel);
                    view! {
                        <Frame @node_ref=&panel>
                            <Button @node_ref=&inside label="Inside" on_click={|| {}} />
                        </Frame>
                    }
                }</beui::unstyled::Overlay>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let at = harness.rect(opener.get()).center();
    harness.click(at);
    for round in ["first", "second"] {
        assert!(
            harness.document().focus_is_within(opener.get()),
            "before the {round} opening what opens it has the focus"
        );
        open.set(true);
        harness.frame(Vec::new());
        assert!(
            harness.document().focus_is_within(inside.get()),
            "the {round} opening takes it from there"
        );
        open.set(false);
        harness.frame(Vec::new());
        assert!(inside.try_get().is_some(), "the layer is on its way out");
    }
}
