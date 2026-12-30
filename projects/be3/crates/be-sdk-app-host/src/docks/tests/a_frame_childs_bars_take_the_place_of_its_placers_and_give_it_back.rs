use super::*;
use be_sdk_api::{
    DockAlign, DockBar, DockBarEdge, DockBarMove, DockBarPlacement, DockCover, DockDragStage,
    DockEdge, Pos2, Rect, Vec2,
};

const FRAMER: EditorInstanceId = EditorInstanceId(4);
const FRAME_CHILD: ChildId = ChildId(30);
const FRAMER_BLOCK: Uuid = Uuid::from_u128(0xc);

fn bar(tab: u64, owner: u64, placement: DockBarPlacement) -> DockBar {
    DockBar {
        tab: path(&[], tab),
        key: "tools".to_owned(),
        owner: Some(path(&[], owner)),
        placement,
        size: Vec2 { x: 160.0, y: 32.0 },
        vertical: false,
        open: false,
        lent: false,
        display: None,
        like: None,
    }
}

fn root_hosts(docks: &mut Docks, bars: Vec<DockPlacedBar>, covers: Vec<DockCover>) {
    let delivered = docks.delivered.get(&(ROOT, OUTER_CHILD)).unwrap().clone();
    host(
        docks,
        DockHold::Hosted(DockHosted {
            arranged: DockArranged {
                bars,
                ..DockArranged::default()
            },
            tabs: delivered.tabs.iter().map(|tab| tab.tab.clone()).collect(),
            focused: None,
            shown: None,
            visible: vec![path(&[], 1)],
            fullscreen: None,
            mode: be_sdk_api::DockMode::Tiled,
            covers,
            areas: Vec::new(),
            windows: Vec::new(),
            pointed: None,
            called: None,
            carried: None,
        }),
    );
}

fn delivered_bars(docks: &Docks) -> Vec<(DockTabPath, Option<DockTabPath>, DockBarPlacement)> {
    docks
        .delivered
        .get(&(ROOT, OUTER_CHILD))
        .unwrap()
        .bars
        .iter()
        .map(|bar| (bar.tab.clone(), bar.owner.clone(), bar.placement.clone()))
        .collect()
}

#[test]
fn a_frame_childs_bars_take_the_place_of_its_placers_and_give_it_back() {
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
    let mut outer = outer();
    outer.bars.push(bar(
        3,
        1,
        DockBarPlacement::Over(DockBarEdge {
            edge: DockEdge::Bottom,
            align: DockAlign::Center,
        }),
    ));
    docks.heard("outer", vec![declare(OUTER, Some(outer))]);
    let moved = DockBarPlacement::Beside(DockBarEdge {
        edge: DockEdge::Left,
        align: DockAlign::Center,
    });
    root_hosts(
        &mut docks,
        vec![DockPlacedBar {
            bar: path(&[], 3),
            owner: Some(path(&[], 1)),
            placement: moved.clone(),
            hidden: false,
            home: None,
            display: None,
        }],
        Vec::new(),
    );
    let mut framer = declaration(&[(7, "stage")]);
    framer.bars.push(bar(
        8,
        7,
        DockBarPlacement::Over(DockBarEdge {
            edge: DockEdge::Bottom,
            align: DockAlign::Center,
        }),
    ));
    docks.heard("framer", vec![declare(FRAMER, Some(framer))]);
    updates(&mut docks, "outer");
    updates(&mut docks, "framer");

    let framing = DockedChild {
        child: FRAME_CHILD,
        tab: 1,
        block: FRAMER_BLOCK,
    };
    docks.placed(OUTER, &[], Some(framing));
    assert!(!docks.docked(FRAMER), "its stage stays a frame child");
    assert_eq!(
        delivered_bars(&docks),
        [(path(&[FRAME_CHILD], 8), Some(path(&[], 1)), moved.clone())],
        "its bars join the taken tab's pane where its placer's bar of the same key was, \
         and its placer's bars go"
    );
    let delivered = docks.delivered.get(&(ROOT, OUTER_CHILD)).unwrap();
    assert!(
        delivered.tab(&path(&[FRAME_CHILD], 7)).is_none(),
        "its tabs stay out"
    );
    assert_eq!(
        docks.resolve(ROOT, &path(&[OUTER_CHILD, FRAME_CHILD], 8)),
        Some((FRAMER_BLOCK, 8)),
        "the root places its bar's body"
    );

    root_hosts(&mut docks, Vec::new(), Vec::new());
    let framed = hosted(&mut docks, "framer", FRAMER);
    assert_eq!(
        framed.arranged.bars[0].placement, moved,
        "it hears that place before the root has its bar"
    );

    let cover = Rect::from_min_size(Pos2::new(0.0, 0.0), be_sdk_api::Vec2::new(48.0, 300.0));
    root_hosts(
        &mut docks,
        vec![DockPlacedBar {
            bar: path(&[FRAME_CHILD], 8),
            owner: Some(path(&[], 1)),
            placement: DockBarPlacement::Over(DockBarEdge {
                edge: DockEdge::Top,
                align: DockAlign::Center,
            }),
            hidden: false,
            home: None,
            display: None,
        }],
        vec![DockCover {
            tab: path(&[], 1),
            rect: cover,
        }],
    );
    let framed = hosted(&mut docks, "framer", FRAMER);
    assert_eq!(
        framed.arranged.bars,
        [DockPlacedBar {
            bar: path(&[], 8),
            owner: Some(path(&[], 7)),
            placement: DockBarPlacement::Over(DockBarEdge {
                edge: DockEdge::Top,
                align: DockAlign::Center
            }),
            hidden: false,
            home: None,
            display: None,
        }],
        "it hears where its bar is, owned by its own tab"
    );
    assert_eq!(
        framed.covers,
        [DockCover {
            tab: path(&[], 7),
            rect: cover,
        }]
    );
    let kept = hosted(&mut docks, "outer", OUTER);
    assert_eq!(
        kept.arranged.bars,
        [DockPlacedBar {
            bar: path(&[], 3),
            owner: Some(path(&[], 1)),
            placement: moved.clone(),
            hidden: false,
            home: None,
            display: None,
        }],
        "its placer keeps its hidden bar where it was, on the pane it was on"
    );

    updates(&mut docks, "shell");
    let drag = DockRequest::MoveBar(DockBarMove {
        bar: path(&[], 8),
        at: Pos2::new(4.0, 4.0),
        stage: DockDragStage::Move,
    });
    docks.heard(
        "framer",
        vec![DockMessage::Request(DockInstanceRequest {
            instance: FRAMER,
            request: drag,
        })],
    );
    let asked = updates(&mut docks, "shell");
    assert!(
        matches!(
            asked.as_slice(),
            [(ROOT, DockUpdate::ChildRequest(DockChildRequest { child: OUTER_CHILD, request: DockRequest::MoveBar(moved) }))]
                if moved.bar == path(&[FRAME_CHILD], 8)
        ),
        "its bar's drag reaches the root, got {asked:?}"
    );

    docks.placed(OUTER, &[], None);
    assert_eq!(
        delivered_bars(&docks),
        [(path(&[], 3), Some(path(&[], 1)), moved.clone())],
        "letting the frame go brings its placer's bar back where it was"
    );
    assert!(
        updates(&mut docks, "framer")
            .iter()
            .any(|(to, update)| *to == FRAMER && matches!(update, DockUpdate::Hosted(None))),
        "and the child draws its bars itself again"
    );

    root_hosts(&mut docks, Vec::new(), Vec::new());
    assert_eq!(
        docks.hosted[&OUTER].arranged.bars, kept.arranged.bars,
        "what the root says before it heard of the bar leaves it where it was"
    );

    docks.placed(OUTER, &[], Some(framing));
    assert_eq!(
        delivered_bars(&docks),
        [(path(&[FRAME_CHILD], 8), Some(path(&[], 1)), moved)],
        "its bars come back there each time it takes the frame"
    );
}
