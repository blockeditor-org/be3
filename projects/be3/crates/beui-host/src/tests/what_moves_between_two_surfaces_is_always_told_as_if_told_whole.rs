use beui::HostTransform;
use beui_core::program::accessibility_dump::AccessibilityDump;

use super::*;
use crate::primitives::*;
use crate::reactive::*;

const HALF: f32 = 200.0;
const COLUMNS: usize = 3;

/// What each column holds: the room before each of its boxes and that box's width.
type Boxes = [[Signal<(f32, f32)>; 3]; COLUMNS];

fn document(boxes: Boxes) -> Document {
    build_node(move || {
        view! {
            <List spacing=4.0>
                <ForEach value={move || (0..COLUMNS).collect::<Vec<_>>()}>|column: usize|
                    <Column boxes={boxes[column]} column depth=0 />
                </ForEach>
            </List>
        }
    })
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
    view! {
        <List direction=Direction::Horizontal spacing=0.0>
            <Frame width={move || Extent::px(sized.get().0)} height=4.0 />
            {held}
        </List>
    }
}

fn tell(harness: &mut Harness, held: &mut [AccessibilityDump; 2]) -> [String; 2] {
    let output = harness.frame(Vec::new());
    for (part, held) in held.iter_mut().enumerate() {
        let to_surface = HostTransform {
            origin: Pos2::ZERO,
            scale: Vec2::splat(1.0),
        };
        let size = vec2(HALF, 400.0);
        let origin = pos2(HALF * part as f32, 0.0);
        let tree = output.escaped_accessibility_tree(part as u64, size, origin, to_surface);
        held.update(tree.expect("each surface has a tree"));
    }
    held.each_ref().map(|held| {
        // What heads a surface's tree is in no order: each with all it holds.
        let text = held.rendered().text().replace("\n    ", "\t");
        let mut heads: Vec<&str> = text.lines().collect();
        heads.sort_unstable();
        heads.join("\n")
    })
}

#[test]
fn what_moves_between_two_surfaces_is_always_told_as_if_told_whole() {
    let _root = crate::reactive::RootScope::new();
    let boxes: Boxes = std::array::from_fn(|_| std::array::from_fn(|_| create_signal((0.0, 90.0))));
    let mut harnesses = [(), ()].map(|()| {
        let harness = Harness::sized(document(boxes), vec2(2.0 * HALF, 400.0));
        let half = Rect::from_min_size(Pos2::ZERO, vec2(HALF, 400.0));
        let parts = [half, half.translate(vec2(HALF, 0.0))];
        harness.context().accessibility().set_parts(parts.into());
        harness
    });
    let mut followed = [AccessibilityDump::new(), AccessibilityDump::new()];
    let mut random = 7_u64;
    let mut next = |below: u64| {
        random = random.wrapping_mul(6_364_136_223_846_793_005) ^ (random >> 29) ^ 0x5bd1;
        (random >> 33) % below
    };
    for step in 0..300 {
        let changed = boxes[next(COLUMNS as u64) as usize][next(3) as usize];
        changed.set((20.0 * next(10) as f32, 20.0 + 40.0 * next(9) as f32));
        let [following, whole] = &mut harnesses;
        let told = tell(following, &mut followed);
        whole.context().accessibility().reset();
        let mut afresh = [AccessibilityDump::new(), AccessibilityDump::new()];
        assert_eq!(told, tell(whole, &mut afresh), "after step {step}");
    }
}
