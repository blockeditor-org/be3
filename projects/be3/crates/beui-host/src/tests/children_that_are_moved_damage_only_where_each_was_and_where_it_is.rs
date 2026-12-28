use super::*;
use crate::geometry::vec2;
use crate::primitives::*;
use crate::reactive::*;

const SIDE: f32 = 20.0;

/// A box whose frame has moved it to `at`.
#[component]
fn Carried(at: Signal<Vec2>) -> NodeId {
    view! {
        <Frame translate={move || at.get()}>
            <Frame width=SIDE height=SIDE fill=Color32::WHITE radius=0.0 />
        </Frame>
    }
}

#[test]
fn children_that_are_moved_damage_only_where_each_was_and_where_it_is() {
    let _root = crate::reactive::RootScope::new();
    let first = create_signal(vec2(40.0, 40.0));
    let second = create_signal(vec2(40.0, 260.0));
    let document = build_node(move || {
        view! {
            <Layers>
                <Text>{"a line of the page beneath\n".repeat(20)}</Text>
                <Carried at=first />
                <Carried at=second />
            </Layers>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let mut painted = || -> f32 {
        let output = harness.frame(Vec::new());
        let region = output.main().damaged().expect("something moved");
        let area = |rect: &Rect| rect.width() * rect.height();
        region.rects().iter().map(area).sum()
    };

    let one = SIDE * SIDE;
    first.set(vec2(300.0, 200.0));
    let area = painted();
    assert!(area <= 2.5 * one, "one far away: {area} of a box's {one}");

    first.set(vec2(300.0, 204.0));
    let area = painted();
    assert!(area <= 2.5 * one, "one a little: {area} of a box's {one}");

    first.set(vec2(300.0, 40.0));
    second.set(vec2(44.0, 264.0));
    let area = painted();
    assert!(area <= 5.0 * one, "both: {area} of a box's {one}");
}
