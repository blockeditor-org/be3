use super::*;
use crate::primitives::*;
use crate::{Effect, EffectPart, Sides, WindowId};

const WIDTH: f32 = 100.0;

/// What lies `from` there `to` there across the `width` of what it is in, a pane of an effect that
/// has the parameter `pane`, if any.
#[component]
fn Across(
    from: f32,
    to: f32,
    pane: Option<u8>,
    #[prop(default = WIDTH)] width: f32,
    #[prop(default = NodeRef::new())] node: NodeRef,
    children: Option<Child>,
) -> NodeId {
    let effect = pane.map(|pane| Effect {
        name: "ripples",
        part: EffectPart::Pane {
            params: [pane].into(),
            reach: Sides::ZERO,
            edge: false,
        },
    });
    let padding = Sides::new(from, 0.0, width - to, 0.0);
    match children {
        Some(child) => view! {
            <Frame padding>
                <Frame @node_ref=&node height=9.0 effect>{child}</Frame>
            </Frame>
        },
        None => view! {
            <Frame padding>
                <Frame @node_ref=&node height=9.0 effect />
            </Frame>
        },
    }
}

/// The panes of each slab, and how many of `placed` that lies over.
fn slabs(document: Document, placed: &[NodeRef]) -> Vec<(usize, Vec<u8>)> {
    let mut harness = Harness::sized(document, vec2(WIDTH, 40.0));
    let context = harness.context();
    (context.windows()).set_hosted_effect(WindowId::MAIN, Some("ripples"));
    harness.frame(Vec::new());
    let placed: Vec<NodeId> = placed.iter().map(|node| node.get()).collect();
    let slabs = harness.document().effect_slabs(WindowId::MAIN, &placed);
    let slabs = slabs.into_iter();
    slabs
        .map(|(under, slab)| {
            (
                under,
                slab.panes.iter().map(|pane| pane.params[0]).collect(),
            )
        })
        .collect()
}

#[test]
fn panes_that_overlap_are_of_slabs_in_the_order_they_are_painted() {
    let _root = crate::reactive::RootScope::new();
    let pages = [NodeRef::new(), NodeRef::new()];
    let [first, second] = pages.clone();
    let overlapping = build_node(move || {
        view! {
            <Layers>
                <Across from=0.0 to=40.0 node={first} />
                <Across from=40.0 to=80.0 node={second} />
                <Across from=30.0 to=60.0 pane={Some(1)} />
                <Across from=10.0 to=35.0 pane={Some(2)} />
            </Layers>
        }
    });
    assert_eq!(
        slabs(overlapping, &pages),
        [(2, vec![1]), (2, vec![2])],
        "over the first page only, but over what is over the second too"
    );
    for (to, why) in [
        (9.0, "what a pane holds is of its slab"),
        (6.0, "however thin it is"),
    ] {
        let held = build_node(move || {
            view! {
                <Layers>
                    <Across from=0.0 to=40.0 pane={Some(1)}>
                        <Across from=5.0 to width=40.0 pane={Some(2)} />
                    </Across>
                </Layers>
            }
        });
        assert_eq!(slabs(held, &[]), [(0, vec![1, 2])], "{why}");
    }
    let beside = build_node(move || {
        view! {
            <Layers>
                <Across from=0.0 to=9.0 pane={Some(1)} />
                <Across from=9.0 to=40.0 pane={Some(2)} />
            </Layers>
        }
    });
    assert_eq!(slabs(beside, &[]), [(0, vec![1, 2])], "side by side");
}
