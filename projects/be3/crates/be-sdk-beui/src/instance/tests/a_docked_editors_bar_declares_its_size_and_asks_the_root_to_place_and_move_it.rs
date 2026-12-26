use super::*;
use be_sdk_api::{
    DockAlign, DockBarEdge, DockBarMove, DockBarPlace, DockBarPlacement, DockDragStage, DockEdge,
    DockHosted, DockItem, DockItemKind, DockLayout, DockMessage, DockPane, DockPlacedBar,
    DockRequest, DockTabPath, DockTree, DockUpdate,
};
use beui::dock::{DockAlign as Align, DockBarPlacement as Placement, DockEdge as Edge};

fn hosted(bar: u64, placement: DockBarPlacement) -> DockUpdate {
    let stage = DockTabPath::own(1);
    DockUpdate::Hosted(Some(DockHosted {
        layout: DockLayout {
            tree: DockTree {
                items: vec![
                    DockItem {
                        depth: 0,
                        kind: DockItemKind::Pane(DockPane {
                            key: "stage".to_owned(),
                            active: Some(0),
                            vertical: false,
                            icons_only: false,
                            sidebar: 180.0,
                            keep: false,
                            area: Some("stage".to_owned()),
                            empty: None,
                            bare: true,
                            hide_empty_bar: false,
                        }),
                    },
                    DockItem {
                        depth: 1,
                        kind: DockItemKind::Tab(stage.clone()),
                    },
                ],
                focus: Some(stage.clone()),
            },
            homes: Vec::new(),
            unlocked: Vec::new(),
            compact: Vec::new(),
            auto_hidden: Vec::new(),
            bars: vec![DockPlacedBar {
                bar: DockTabPath::own(bar),
                owner: Some(stage.clone()),
                placement,
                hidden: false,
                pane: None,
                home: None,
                display: None,
            }],
            outside: Vec::new(),
        },
        tabs: vec![stage.clone()],
        focused: Some(stage.clone()),
        shown: None,
        visible: vec![stage],
        fullscreen: None,
        mode: be_sdk_api::DockMode::Tiled,
        covers: Vec::new(),
        restored: 0,
        areas: Vec::new(),
        windows: Vec::new(),
        pointed: None,
        called: None,
    }))
}

fn press(at: beui::Pos2) -> beui::PointerPress {
    beui::PointerPress {
        window: beui::WindowId::MAIN,
        pos: at,
        local: at,
        size: beui::Vec2::ZERO,
        fraction: beui::Vec2::ZERO,
        clicks: 1,
        modifiers: beui::Modifiers::default(),
        touch: false,
        pen: None,
        predicted: None,
        time: beui::reactive::now(),
        pointer: beui::PointerId::Mouse,
    }
}

fn requests(session: &mut EditorSession) -> Vec<DockRequest> {
    dock_messages(session)
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Request(request) => Some(request.request),
            _ => None,
        })
        .collect()
}

#[test]
fn a_docked_editors_bar_declares_its_size_and_asks_the_root_to_place_and_move_it() {
    let mut session = barred_session();
    show_docked(&mut session, &[(View::MAIN, 0)], true);
    let declaration = dock_messages(&mut session)
        .into_iter()
        .find_map(|message| match message {
            DockMessage::Declare(declare) => declare.declaration,
            _ => None,
        })
        .expect("the docked editor declares its dock");
    declaration
        .validate_own()
        .expect("a docked editor declares only its own bars");
    let [bar] = declaration.bars.as_slice() else {
        panic!("the dock declares its one bar, not {:?}", declaration.bars);
    };
    assert_eq!(bar.key, "3");
    let (block_type, key) = bar
        .kind
        .split_once('/')
        .expect("a bar's kind names its type");
    assert!(
        Uuid::try_parse(block_type).is_ok() && key == "3",
        "a bar's kind is the editor's block type and the bar's key: {}",
        bar.kind
    );
    assert_eq!(bar.owner, Some(DockTabPath::own(1)));
    assert_eq!(
        bar.placement,
        DockBarPlacement::Over(DockBarEdge {
            edge: DockEdge::Top,
            align: DockAlign::Center
        })
    );
    let id = bar.tab.tab;
    let pane = declaration.nest().unwrap();
    assert!(pane.panes()[0].bare, "the bare pane says so");

    session.host().receive_dock_updates(vec![hosted(
        id,
        DockBarPlacement::Beside(DockBarEdge {
            edge: DockEdge::Right,
            align: DockAlign::Center,
        }),
    )]);
    let shown = [(View::MAIN, 0), (View::dock(ViewId(id)), 1)];
    show_docked(&mut session, &shown, true);
    show_docked(&mut session, &shown, true);

    let control = BAR
        .with(std::cell::Cell::get)
        .expect("the bar's body is built in its own region");
    assert!(control.is_hosted());
    assert_eq!(
        control.placement(),
        Placement::Beside(Edge::Right, Align::Center)
    );
    assert_eq!(control.direction(), beui::Direction::Vertical);
    let sized = dock_messages(&mut session)
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Declare(declare) => declare.declaration,
            _ => None,
        })
        .next_back()
        .expect("the editor declares again once its bar is measured");
    let size = sized.bars[0].size;
    assert_eq!((size.x, size.y), (24.0, 120.0));
    assert!(!sized.bars[0].open);

    let asking = BAR_ASKING
        .with(std::cell::Cell::get)
        .expect("the bar's body is built");
    for open in [true, false] {
        asking.set(open);
        show_docked(&mut session, &shown, true);
        let declared = dock_messages(&mut session)
            .into_iter()
            .filter_map(|message| match message {
                DockMessage::Declare(declare) => declare.declaration,
                _ => None,
            })
            .next_back()
            .expect("the editor says whether something opened from its bar shows");
        assert_eq!(declared.bars[0].open, open);
    }

    let empty = BAR_EMPTY
        .with(std::cell::Cell::get)
        .expect("the bar's body is built");
    for (emptied, size) in [(true, (0.0, 0.0)), (false, (24.0, 120.0))] {
        empty.set(emptied);
        show_docked(&mut session, &shown, true);
        let declared = dock_messages(&mut session)
            .into_iter()
            .filter_map(|message| match message {
                DockMessage::Declare(declare) => declare.declaration,
                _ => None,
            })
            .next_back()
            .expect("the editor says how large its bar is as that changes");
        let declared = declared.bars[0].size;
        assert_eq!((declared.x, declared.y), size, "emptied: {emptied}");
    }

    control.place(Placement::Beside(Edge::Bottom, Align::Center));
    control.pop_out();
    control.begin_move(press(beui::pos2(4.0, 6.0)));
    control.begin_move(press(beui::pos2(30.0, 60.0)));
    control.end_move(false);
    control.begin_move(press(beui::pos2(4.0, 6.0)));
    control.end_move(true);
    // One that empties as it is carried puts itself down, its grip gone with the rest.
    control.begin_move(press(beui::pos2(4.0, 6.0)));
    empty.set(true);
    show_docked(&mut session, &shown, true);
    let moved = |at: (f32, f32), stage| {
        DockRequest::MoveBar(DockBarMove {
            bar: DockTabPath::own(id),
            at: be_sdk_api::Pos2::new(at.0, at.1),
            stage,
        })
    };
    assert_eq!(
        requests(&mut session),
        [
            DockRequest::PlaceBar(DockBarPlace {
                bar: DockTabPath::own(id),
                placement: Some(DockBarPlacement::Beside(DockBarEdge {
                    edge: DockEdge::Bottom,
                    align: DockAlign::Center,
                })),
            }),
            DockRequest::PlaceBar(DockBarPlace {
                bar: DockTabPath::own(id),
                placement: None,
            }),
            moved((4.0, 6.0), DockDragStage::Move),
            moved((30.0, 60.0), DockDragStage::Move),
            moved((30.0, 60.0), DockDragStage::Drop),
            moved((4.0, 6.0), DockDragStage::Move),
            moved((4.0, 6.0), DockDragStage::Cancel),
            moved((4.0, 6.0), DockDragStage::Move),
            moved((4.0, 6.0), DockDragStage::Cancel),
        ]
    );
}
