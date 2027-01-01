use be_sdk_api::Occluder;

use super::*;

#[test]
fn a_placers_occluders_take_the_presses_over_its_children() {
    // A live child at the placer's left, with its menu's occluder over the child's top: the
    // placer is hit beside the child and over the occluder.
    let whole = rect((0.0, 0.0), (100.0, 80.0));
    let first = rect((0.0, 0.0), (40.0, 80.0));
    let menu = rect((0.0, 0.0), (60.0, 20.0));
    let mut placer = Layer {
        id: PLACER,
        surface: Surface::Root(1),
        size: (100, 80),
        transform: Affine::IDENTITY,
        clip: whole,
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        held: false,
        keeps_finger: false,
        input: LayerInput::default(),
    };
    let hole_of = |rect: Rect, occluders: Vec<Rect>| {
        let child = placed(rect, ChildMode::Live);
        let mut cut = hole(&child, child.rect.size(), 1.0, whole);
        cut.occluders = occluders;
        cut
    };
    placer.input.holes = vec![hole_of(first, vec![menu])];
    let hits = |placer: &Layer, at: (f32, f32)| placer.takes(pos2(at.0, at.1));
    assert!(hits(&placer, (10.0, 10.0)), "over the occluder");
    assert!(hits(&placer, (70.0, 40.0)), "beside the child");
    assert!(
        !hits(&placer, (10.0, 40.0)),
        "in the child, outside the occluder"
    );

    // Two children side by side, and an occluder over both placed after only the first: it
    // hides the first, so the placer takes the presses over it there, but not the second,
    // which keeps them: each hole has its own occluders.
    let second = rect((50.0, 0.0), (90.0, 80.0));
    let band = rect((0.0, 0.0), (100.0, 20.0));
    placer.input.holes = vec![hole_of(first, vec![band]), hole_of(second, Vec::new())];
    assert!(
        hits(&placer, (10.0, 10.0)),
        "over the first child, under the occluder hiding it"
    );
    assert!(
        !hits(&placer, (60.0, 10.0)),
        "over the second child, which it does not hide"
    );
    assert!(
        !hits(&placer, (10.0, 40.0)) && !hits(&placer, (60.0, 40.0)),
        "below the band, in each child"
    );

    // The child is hit everywhere but under the occluder.
    // So is what is placed in the child, wherever it is there.
    let child = Layer {
        id: LayerId(2),
        size: (40, 80),
        input: LayerInput::default(),
        ..placer.clone()
    };
    let inner = Layer {
        id: LayerId(3),
        size: (30, 40),
        transform: Affine {
            x: 5.0,
            y: 10.0,
            ..Affine::IDENTITY
        },
        ..child.clone()
    };
    let mut shown = [child, inner];
    let stacked = Stacked {
        at: 0,
        occluders: vec![band],
        inert: false,
    };
    Stack::new(placer.clone(), None).cover(&mut shown, &stacked);
    let below = |min: (f32, f32), max: (f32, f32)| Area::Region(vec![rect(min, max)]);
    assert_eq!(shown[0].input.hit, below((0.0, 20.0), (40.0, 80.0)));
    assert_eq!(shown[1].input.hit, below((0.0, 10.0), (30.0, 40.0)));

    // An occluder hides only the children placed before it.
    let mut placements = ChildPlacements {
        instance: EditorInstanceId(1),
        view: ViewId::MAIN,
        children: vec![
            placed(first, ChildMode::Live),
            placed(second, ChildMode::Live),
        ],
        occluders: vec![Occluder {
            after: 1,
            rect: band,
        }],
        after: None,
    };
    assert_eq!(occluders_of(&placements, 0), vec![band]);
    assert!(occluders_of(&placements, 1).is_empty());
    placements.occluders[0].after = 0;
    assert!(occluders_of(&placements, 0).is_empty());

    // None hides a child placed above its placer, which shows over all the placer draws.
    placements.occluders[0].after = 1;
    placements.children[0].layer = ChildLayer::Above;
    assert!(
        occluders_of(&placements, 0).is_empty(),
        "a child shown over the occluder keeps its presses"
    );
}
