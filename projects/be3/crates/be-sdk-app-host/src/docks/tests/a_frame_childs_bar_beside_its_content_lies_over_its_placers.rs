use super::*;
use be_sdk_api::{DockAlign, DockBar, DockBarEdge, DockBarPlacement, DockEdge, Vec2};

const FRAMER: EditorInstanceId = EditorInstanceId(4);
const FRAME_CHILD: ChildId = ChildId(30);

#[test]
fn a_frame_childs_bar_beside_its_content_lies_over_its_placers() {
    let mut docks = Docks::default();
    docks.register(ROOT, "shell", None);
    docks.register(OUTER, "outer", Some(of(ROOT, OUTER_CHILD)));
    docks.register(FRAMER, "framer", Some(of(OUTER, FRAME_CHILD)));
    let edge = DockBarEdge {
        edge: DockEdge::Top,
        align: DockAlign::Start,
    };
    let bar = |tab: u64, owner: u64| DockBar {
        tab: path(&[], tab),
        key: format!("bar {tab}"),
        owner: Some(path(&[], owner)),
        placement: DockBarPlacement::Beside(edge.clone()),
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
    placer.bars.push(bar(3, 1));
    docks.heard("outer", vec![declare(OUTER, Some(placer))]);
    let mut framer = declaration(&[(7, "stage")]);
    framer.bars.push(bar(8, 7));
    docks.heard("framer", vec![declare(FRAMER, Some(framer))]);
    let placements = |docks: &Docks| {
        let delivered = &docks.delivered[&(ROOT, OUTER_CHILD)];
        (delivered.bars.iter())
            .map(|bar| (bar.tab.clone(), bar.placement.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        placements(&docks),
        [(path(&[], 3), DockBarPlacement::Beside(edge.clone()))],
        "a page's own bar has its band"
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
        [(
            path(&[FRAME_CHILD], 8),
            DockBarPlacement::Over(edge.clone())
        )],
        "a band would move what the placer shows as the child takes its frame"
    );
}
