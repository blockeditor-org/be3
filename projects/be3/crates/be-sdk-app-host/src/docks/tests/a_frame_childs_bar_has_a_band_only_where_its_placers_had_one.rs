use super::*;
use be_sdk_api::{DockAlign, DockBar, DockBarEdge, DockBarPlacement, DockEdge, Vec2};

const FRAMER: EditorInstanceId = EditorInstanceId(4);
const FRAME_CHILD: ChildId = ChildId(30);

#[test]
fn a_frame_childs_bar_has_a_band_only_where_its_placers_had_one() {
    let edge = DockBarEdge {
        edge: DockEdge::Top,
        align: DockAlign::Start,
    };
    let beside = DockBarPlacement::Beside(edge.clone());
    let over = DockBarPlacement::Over(edge);
    for declared in [&beside, &over] {
        for placers in [&beside, &over] {
            takes_the_frame(placers, declared, placers);
        }
    }
}

/// A child whose bar is `declared` in one place takes the frame of a placer whose bar is at
/// `placers`, along the same edge, and its bar comes to lie at `lies`.
fn takes_the_frame(
    placers: &DockBarPlacement,
    declared: &DockBarPlacement,
    lies: &DockBarPlacement,
) {
    let mut docks = Docks::default();
    docks.register(ROOT, "shell", None);
    docks.register(OUTER, "outer", Some(of(ROOT, OUTER_CHILD)));
    docks.register(FRAMER, "framer", Some(of(OUTER, FRAME_CHILD)));
    let bar = |tab: u64, owner: u64, placement: &DockBarPlacement| DockBar {
        tab: path(&[], tab),
        key: format!("bar {tab}"),
        owner: Some(path(&[], owner)),
        placement: placement.clone(),
        size: Vec2 { x: 160.0, y: 32.0 },
        vertical: false,
        open: false,
        display: None,
        like: None,
    };
    docks.placed(
        ROOT,
        &[DockedChild {
            child: OUTER_CHILD,
            tab: 100,
            block: OUTER_BLOCK,
        }],
        None,
    );
    let mut placer = outer();
    placer.bars.push(bar(3, 1, placers));
    docks.heard("outer", vec![declare(OUTER, Some(placer))]);
    let mut framer = declaration(&[(7, "stage")]);
    framer.bars.push(bar(8, 7, declared));
    docks.heard("framer", vec![declare(FRAMER, Some(framer))]);
    let placements = |docks: &Docks| {
        let delivered = &docks.delivered[&(ROOT, OUTER_CHILD)];
        (delivered.bars.iter())
            .map(|bar| (bar.tab.clone(), bar.placement.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        placements(&docks),
        [(path(&[], 3), placers.clone())],
        "a page's own bar is where it says"
    );

    docks.placed(
        OUTER,
        &[],
        Some(DockedChild {
            child: FRAME_CHILD,
            tab: 1,
            block: Uuid::from_u128(0xc),
        }),
    );
    assert_eq!(
        placements(&docks),
        [(path(&[FRAME_CHILD], 8), lies.clone())],
        "a band that came or went would move what the placer shows as the child takes its frame"
    );
}
