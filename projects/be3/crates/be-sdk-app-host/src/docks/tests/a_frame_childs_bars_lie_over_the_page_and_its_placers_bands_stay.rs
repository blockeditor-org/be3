use super::*;
use be_sdk_api::{DockAlign, DockBar, DockBarEdge, DockBarPlacement, DockEdge, Vec2};

const FRAMER: EditorInstanceId = EditorInstanceId(4);
const FRAME_CHILD: ChildId = ChildId(30);

#[test]
fn a_frame_childs_bars_lie_over_the_page_and_its_placers_bands_stay() {
    let at = |edge: DockEdge| DockBarEdge {
        edge,
        align: DockAlign::Start,
    };
    let beside = |edge| DockBarPlacement::Beside(at(edge));
    let over = |edge| DockBarPlacement::Over(at(edge));
    let (top, left) = (DockEdge::Top, DockEdge::Left);
    let placers = (path(&[], 3), beside(top));
    let childs = |placement| (path(&[FRAME_CHILD], 8), placement);

    assert_eq!(
        bars(&taken(&beside(top), None, None)),
        [placers.clone()],
        "a child without bars"
    );
    for declared in [beside(top), over(top)] {
        assert_eq!(
            bars(&taken(&beside(top), Some(&declared), None)),
            [placers.clone(), childs(over(top))]
        );
        assert_eq!(
            bars(&taken(&over(top), Some(&declared), None)),
            [childs(over(top))],
            "a bar over the page makes way"
        );
        assert_eq!(
            bars(&taken(&beside(top), Some(&declared), Some(&beside(left)))),
            [placers.clone(), childs(over(left))],
            "one the person moved is along the edge they put it"
        );
    }

    let mut docks = taken(&beside(top), Some(&beside(top)), None);
    let inner = EditorInstanceId(5);
    docks.register(inner, "inner", Some(of(FRAMER, ChildId(40))));
    let mut declared = declaration(&[(9, "stage")]);
    declared.bars.push(bar(10, 9, &beside(left)));
    docks.heard("inner", vec![declare(inner, Some(declared))]);
    docks.placed(
        FRAMER,
        &[],
        Some(DockedChild {
            child: ChildId(40),
            tab: 7,
            block: Uuid::from_u128(0xd),
        }),
    );
    assert_eq!(
        bars(&docks),
        [placers, (path(&[FRAME_CHILD, ChildId(40)], 10), over(left))],
        "a child of the child brings no band of either"
    );
}

/// The bars, and where they lie, as a child takes the frame of a placer whose bar is at `placers`:
/// the child's, `declared` in one place, was then `moved` to another, or it has none.
fn taken(
    placers: &DockBarPlacement,
    declared: Option<&DockBarPlacement>,
    moved: Option<&DockBarPlacement>,
) -> Docks {
    let mut docks = Docks::default();
    docks.register(ROOT, "shell", None);
    docks.register(OUTER, "outer", Some(of(ROOT, OUTER_CHILD)));
    docks.register(FRAMER, "framer", Some(of(OUTER, FRAME_CHILD)));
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
    (framer.bars).extend(declared.map(|declared| bar(8, 7, declared)));
    docks.heard("framer", vec![declare(FRAMER, Some(framer))]);
    if let Some(moved) = moved {
        let parked = Parked {
            placement: moved.clone(),
            hidden: false,
            display: None,
        };
        docks.parked.insert((FRAMER, 8), parked);
    }
    docks.placed(
        OUTER,
        &[],
        Some(DockedChild {
            child: FRAME_CHILD,
            tab: 1,
            block: Uuid::from_u128(0xc),
        }),
    );
    docks
}

fn bar(tab: u64, owner: u64, placement: &DockBarPlacement) -> DockBar {
    DockBar {
        tab: path(&[], tab),
        key: format!("bar {tab}"),
        owner: Some(path(&[], owner)),
        placement: placement.clone(),
        size: Vec2 { x: 160.0, y: 32.0 },
        vertical: false,
        open: false,
        display: None,
        like: None,
    }
}

fn bars(docks: &Docks) -> Vec<(DockTabPath, DockBarPlacement)> {
    let bars = &docks.delivered[&(ROOT, OUTER_CHILD)].bars;
    (bars.iter())
        .map(|bar| (bar.tab.clone(), bar.placement.clone()))
        .collect()
}
