use super::*;
use crate::primitives::{Frame, List, Replica};
use crate::reactive::*;

#[test]
fn a_node_that_changes_while_a_replica_draws_it_is_drawn_changed() {
    let _root = RootScope::new();
    let (red, blue) = (
        Color32::from_rgb(200, 30, 30),
        Color32::from_rgb(30, 30, 200),
    );
    let fill = create_signal(red);
    let document = build_node(move || {
        let item = view! {
            <Frame width=40.0 height=20.0>
                <Frame width=40.0 height=20.0 fill={fill} />
            </Frame>
        };
        view! {
            <List spacing=10.0>
                {item}
                <Frame @test_id="shown" width=40.0 height=20.0>
                    <Replica of={Some(item)} />
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    fill.set(blue);
    harness.settle();
    let drawn: Vec<(Rect, Color32)> = harness
        .frame(Vec::new())
        .main()
        .shapes()
        .iter()
        .filter_map(|shape| match shape {
            crate::painter::Shape::Rect { rect, color, .. } => Some((*rect, *color)),
            _ => None,
        })
        .collect();
    let shown = harness.rect(harness.find("shown")).min;
    assert_eq!(
        drawn,
        vec![(Rect::from_min_size(shown, vec2(40.0, 20.0)), blue)]
    );
}
