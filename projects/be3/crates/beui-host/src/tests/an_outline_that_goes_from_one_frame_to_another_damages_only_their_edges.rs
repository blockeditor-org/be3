use super::*;
use crate::Outline;
use crate::primitives::*;
use crate::reactive::*;

/// As the focus does, from one window to the one beside it.
#[test]
fn an_outline_that_goes_from_one_frame_to_another_damages_only_their_edges() {
    let _root = crate::reactive::RootScope::new();
    let first = create_signal(true);
    let (left, right) = (NodeRef::new(), NodeRef::new());
    let ring = |shown: bool| shown.then(|| Outline::new(Color32::WHITE, 2.0));
    let document = build_node(move || {
        view! {
            <List direction=Direction::Horizontal align=Align::Start spacing=20.0>
                <Frame
                    @node_ref=&left
                    width=100.0
                    height=100.0
                    fill=Color32::BLACK
                    radius=8.0
                    outline={move || ring(first.get())}
                />
                <Frame
                    @node_ref=&right
                    width=100.0
                    height=100.0
                    fill=Color32::BLACK
                    radius=8.0
                    outline={move || ring(!first.get())}
                />
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    first.set(false);
    let damage = harness.frame(Vec::new()).main().damage;
    for frame in [left, right] {
        let rect = harness.rect(frame.get());
        let touches = |place: Rect| (damage.rects().iter()).any(|rect| rect.intersects(place));
        assert!(
            !touches(rect.shrink(20.0)),
            "nothing changed within {rect:?}: {damage:?}"
        );
        for corner in [rect.min, rect.max, rect.left_bottom(), rect.right_top()] {
            assert!(touches(Rect::from_center_size(corner, Vec2::splat(1.0))));
        }
        for middle in [
            pos2(rect.left(), rect.center().y),
            pos2(rect.right(), rect.center().y),
        ] {
            assert!(touches(Rect::from_center_size(middle, Vec2::splat(1.0))));
        }
    }
}
