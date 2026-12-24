use be_lib_stable_hash::HashMap;
use beui::HostTransform;
use beui::layer::OverlayAnchor;
use beui_core::program::accessibility_dump::AccessibilityDump;

use super::*;
use crate::primitives::*;
use crate::reactive::*;

const HALF: f32 = 200.0;
const COLUMNS: usize = 4;

/// What each column holds: the room before each of its boxes and that box's width.
type Boxes = [[Signal<(f32, f32)>; 3]; COLUMNS];

/// What the document reads: its boxes, the order of its columns and where its overlay is.
#[derive(Clone, Copy)]
struct Shown {
    boxes: Boxes,
    order: Signal<Vec<usize>>,
    overlay: Signal<Pos2>,
}

/// The document of `shown`, drawn on the surfaces of `parts`.
fn harness(shown: Shown, parts: &[(u64, Rect)]) -> Harness {
    let document = build_node(move || {
        view! {
            <List spacing=4.0>
                <ForEach value={move || shown.order.get()}>|column: usize|
                    <Column boxes={shown.boxes[column]} column depth=0 />
                </ForEach>
                <Overlay anchor={move || OverlayAnchor::Point(shown.overlay.get())} open=true>
                    <Frame @test_id="overlay" width=60.0 height=20.0>
                        <Text>"Over"</Text>
                    </Frame>
                </Overlay>
            </List>
        }
    });
    let harness = Harness::sized(document, vec2(2.0 * HALF, 400.0));
    harness.context().accessibility().set_parts(parts.into());
    harness
}

/// A box holding the next, after its own room: every other one is named, so is described.
#[component]
fn Column(boxes: [Signal<(f32, f32)>; 3], column: usize, depth: usize) -> crate::NodeId {
    let sized = boxes[depth];
    let inner = move || match depth + 1 < boxes.len() {
        true => view! {
            <Column boxes column depth={depth + 1} />
        },
        false => view! {
            <Text>{format!("{column} deepest")}</Text>
        },
    };
    let held = match (column + depth).is_multiple_of(2) {
        true => view! {
            <Frame
                width={move || Extent::px(sized.get().1)}
                @test_id={format!("box.{column}.{depth}")}
            >
                {inner()}
            </Frame>
        },
        false => view! {
            <Frame width={move || Extent::px(sized.get().1)}>{inner()}</Frame>
        },
    };
    // Some have nothing beside them that is on one surface as they move.
    match column % 2 {
        0 => view! {
            <List direction=Direction::Horizontal spacing=0.0>
                <Frame width={move || Extent::px(sized.get().0)} height=4.0 />
                {held}
            </List>
        },
        _ => view! {
            <Frame padding={move || Sides::new(sized.get().0, 0.0, 0.0, 0.0)}>{held}</Frame>
        },
    }
}

/// The surfaces the document is drawn on in turn: they come, go, are resized and change places.
fn surfaces(at: usize) -> Vec<(u64, Rect)> {
    let across = |number: u64, left: f32, right: f32, height: f32| {
        let area = Rect::from_min_max(pos2(left, 0.0), pos2(right, height));
        (number, area)
    };
    match at {
        0 => vec![across(0, 0.0, HALF, 400.0), across(1, HALF, 400.0, 400.0)],
        1 => vec![across(1, HALF, 400.0, 400.0), across(0, 0.0, HALF, 400.0)],
        2 => vec![across(0, 0.0, HALF, 400.0), across(1, HALF, 400.0, 30.0)],
        3 => vec![across(1, 100.0, 400.0, 400.0), across(2, 0.0, 100.0, 400.0)],
        _ => vec![
            across(2, 0.0, 100.0, 400.0),
            across(0, 100.0, 300.0, 400.0),
            across(1, 300.0, 400.0, 400.0),
        ],
    }
}

/// Runs a frame, and answers what each surface was told in all, in its order.
fn tell(
    harness: &mut Harness,
    parts: &[(u64, Rect)],
    held: &mut HashMap<u64, AccessibilityDump>,
) -> Vec<String> {
    let output = harness.frame(Vec::new());
    held.retain(|number, _| parts.iter().any(|(part, _)| part == number));
    let told = parts.iter().map(|(number, area)| {
        let to_surface = HostTransform {
            origin: Pos2::ZERO,
            scale: Vec2::splat(1.0),
        };
        let tree = output.escaped_accessibility_tree(*number, area.size(), area.min, to_surface);
        let held = held.entry(*number).or_insert_with(AccessibilityDump::new);
        held.update(tree.expect("each surface has a tree"));
        held.rendered().text().to_owned()
    });
    told.collect()
}

#[test]
fn what_moves_between_two_surfaces_is_always_told_as_if_told_whole() {
    let _root = crate::reactive::RootScope::new();
    let shown = Shown {
        boxes: std::array::from_fn(|_| std::array::from_fn(|_| create_signal((0.0, 90.0)))),
        order: create_signal((0..COLUMNS).collect()),
        overlay: create_signal(pos2(20.0, 100.0)),
    };
    let mut parts = surfaces(0);
    let mut following = harness(shown, &parts);
    let mut followed = HashMap::default();
    let mut random = 7_u64;
    let mut next = |below: u64| {
        random = random.wrapping_mul(6_364_136_223_846_793_005) ^ (random >> 29) ^ 0x5bd1;
        (random >> 33) % below
    };
    for step in 0..400 {
        match next(8) {
            0 => {
                parts = surfaces(next(5) as usize);
                let accessibility = following.context().accessibility();
                accessibility.set_parts(parts.as_slice().into());
            }
            1 => shown.order.update(|order| {
                let moved = order.remove(next(COLUMNS as u64) as usize);
                order.insert(next(COLUMNS as u64) as usize, moved);
            }),
            2 => shown.overlay.set(pos2(20.0 * next(17) as f32, 100.0)),
            _ => {
                let changed = shown.boxes[next(COLUMNS as u64) as usize][next(3) as usize];
                changed.set((20.0 * next(10) as f32, 20.0 + 40.0 * next(9) as f32));
            }
        }
        let told = tell(&mut following, &parts, &mut followed);
        let afresh = tell(&mut harness(shown, &parts), &parts, &mut HashMap::default());
        assert_eq!(told, afresh, "after step {step}");
    }
}
