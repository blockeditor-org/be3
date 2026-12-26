use beui::HostTransform;
use beui::layer::OverlayAnchor;
use beui_core::program::accessibility_dump::AccessibilityDump;

use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROWS: usize = 100;
const HALF: Vec2 = Vec2::new(200.0, 2000.0);

fn parts() -> [(u64, Rect); 2] {
    let left = Rect::from_min_size(Pos2::ZERO, HALF + vec2(0.0, 400.0));
    [(0, left), (1, left.translate(vec2(HALF.x, 0.0)))]
}

/// The second is drawn at twice the scale.
fn tree(output: &FrameOutput, part: usize) -> accesskit::TreeUpdate {
    let scale = part as f32 + 1.0;
    let to_surface = HostTransform {
        origin: Pos2::ZERO,
        scale: Vec2::splat(scale),
    };
    let origin = to_surface.point(parts()[part].1.min);
    output
        .escaped_accessibility_tree(part as u64, HALF * scale, origin, to_surface)
        .expect("each surface has a tree")
}

/// Runs a frame, and answers how many nodes it sent each surface beside the surface's own, and
/// how many it walked.
fn sent(harness: &mut Harness, held: &mut [AccessibilityDump; 2]) -> ([usize; 2], usize) {
    let output = harness.frame(Vec::new());
    let mut sent = [0, 0];
    for (part, held) in held.iter_mut().enumerate() {
        let update = tree(&output, part);
        sent[part] = update.nodes.len() - 1;
        held.update(update);
    }
    let work = harness.document().performance().latest().work;
    (sent, work.walked_nodes)
}

#[test]
fn a_document_drawn_on_two_surfaces_tells_each_only_what_changed_of_its_own() {
    let _root = crate::reactive::RootScope::new();
    let names = [
        create_signal("first".to_owned()),
        create_signal("second".to_owned()),
    ];
    let at = create_signal(pos2(20.0, 100.0));
    let document = build_node(move || {
        let side = move |side: usize| {
            view! {
                <Frame width={HALF.x} height={HALF.y} @test_id={format!("side.{side}")}>
                    <List spacing=0.0>
                        <Text>{names[side]}</Text>
                        <ForEach value={move || (1..ROWS).collect::<Vec<_>>()}>|row: usize|
                            <Text>{format!("{side} row {row}")}</Text>
                        </ForEach>
                    </List>
                </Frame>
            }
        };
        view! {
            <List direction=Direction::Horizontal spacing=0.0>
                {side(0)}
                <List spacing=0.0>
                    {side(1)}
                    <Overlay anchor={move || OverlayAnchor::Point(at.get())} open=true>
                        <Frame @test_id="window" width=60.0 height=40.0>
                            <List spacing=0.0>
                                <ForEach value={move || (0..ROWS).collect::<Vec<_>>()}>|row: usize|
                                    <Text>{format!("window row {row}")}</Text>
                                </ForEach>
                            </List>
                        </Frame>
                    </Overlay>
                </List>
            </List>
        }
    });
    let mut harness = Harness::sized(document, vec2(2.0 * HALF.x, HALF.y));
    harness.context().accessibility().set_parts(parts().into());
    let mut held = [AccessibilityDump::new(), AccessibilityDump::new()];
    let (first, _) = sent(&mut harness, &mut held);
    assert!(first[0] > 2 * ROWS && first[1] > ROWS && first[1] < 2 * ROWS);
    assert_eq!(
        sent(&mut harness, &mut held),
        ([0, 0], 1),
        "nothing changed"
    );
    let where_shown = |held: &[AccessibilityDump; 2], part: usize| {
        held[part].rendered().test_ids().rect("window")
    };
    let size = vec2(60.0, 40.0);
    assert_eq!(
        where_shown(&held, 0),
        Some(Rect::from_min_size(pos2(20.0, 100.0), size)),
        "the window is told of where it shows, whatever holds it"
    );
    assert_eq!(where_shown(&held, 1), None);

    for (side, name) in names.into_iter().enumerate() {
        name.set(format!("{side} renamed"));
        let (nodes, walked) = sent(&mut harness, &mut held);
        let mut one = [0, 0];
        one[side] = 1;
        assert_eq!(nodes, one, "the row renamed alone, on its own surface");
        assert!(walked < ROWS + 20, "{walked} nodes walked");
    }

    for x in [60.0, 90.0, 130.0] {
        at.set(pos2(x, 100.0));
        let (nodes, walked) = sent(&mut harness, &mut held);
        assert!(
            nodes[0] <= 2 && nodes[1] == 0 && walked < 20,
            "a window moved on one surface sends its place: {nodes:?}, {walked} walked"
        );
    }

    at.set(pos2(300.0, 100.0));
    let (nodes, _) = sent(&mut harness, &mut held);
    assert!(
        nodes[0] == 0 && nodes[1] > ROWS,
        "over the edge it goes to the other whole: {nodes:?}"
    );
    assert_eq!(where_shown(&held, 0), None);
    assert_eq!(
        where_shown(&held, 1),
        Some(Rect::from_min_size(pos2(100.0, 100.0), size)),
        "where it is on that one"
    );

    // The second is resized, as a keyboard opening on it does.
    let [first, (number, second)] = parts();
    let shorter = Rect::from_min_max(second.min, second.max - vec2(0.0, 300.0));
    let resized = [first, (number, shorter)];
    harness.context().accessibility().set_parts(resized.into());
    let (nodes, _) = sent(&mut harness, &mut held);
    assert_eq!(nodes, [0, 0], "what stays on each is not told again");
    harness.context().accessibility().set_parts(parts().into());
    assert_eq!(sent(&mut harness, &mut held).0, [0, 0]);

    // Another display stands in for the second: only what was on that goes there,
    // and the first hears again only of the node that holds both.
    let swapped = [first, (2, second)];
    harness.context().accessibility().set_parts(swapped.into());
    let output = harness.frame(Vec::new());
    let whole = HostTransform {
        origin: Pos2::ZERO,
        scale: Vec2::splat(1.0),
    };
    let told = [0, 2].map(|part| {
        let tree = output.escaped_accessibility_tree(part, HALF, Pos2::ZERO, whole);
        tree.expect("each surface has a tree").nodes.len() - 1
    });
    assert!(told[0] <= 1 && told[1] > 2 * ROWS, "{told:?}");
    harness.context().accessibility().set_parts(parts().into());
    sent(&mut harness, &mut held);

    let followed = held
        .each_ref()
        .map(|held| held.rendered().text().to_owned());
    harness.context().accessibility().reset();
    let mut held = [AccessibilityDump::new(), AccessibilityDump::new()];
    sent(&mut harness, &mut held);
    let afresh = held
        .each_ref()
        .map(|held| held.rendered().text().to_owned());
    assert_eq!(followed, afresh, "as told whole");
}
