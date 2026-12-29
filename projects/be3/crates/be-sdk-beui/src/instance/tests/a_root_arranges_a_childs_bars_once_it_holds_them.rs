use super::*;
use be_sdk_api::{
    DockAlign, DockArranged, DockBar, DockBarEdge, DockBarPlacement, DockChildRequest, DockEdge,
    DockPlacedBar, DockRequest, DockTabPath, DockUpdate, Vec2,
};
use beui::dock::{DockAlign as Align, DockBarPlacement as Placement, DockEdge as Edge};

#[test]
fn a_root_arranges_a_childs_bars_once_it_holds_them() {
    let mut session = docked_session();
    show_docked(&mut session, &[(View::MAIN, 6)], false);
    let child = session.placed_children(ViewId::MAIN)[0].child;
    let at = |edge| {
        DockBarPlacement::Beside(DockBarEdge {
            edge,
            align: DockAlign::Center,
        })
    };
    let mut dock = dock_of(vec![dock_tab(5, "Stage")]);
    dock.bars.push(DockBar {
        tab: DockTabPath::own(9),
        key: "tools".to_owned(),
        kind: "canvas/tools".to_owned(),
        owner: Some(DockTabPath::own(5)),
        placement: at(DockEdge::Top),
        size: Vec2 { x: 100.0, y: 20.0 },
        direction: be_sdk_api::DockDirection::Horizontal,
        open: false,
        pane: None,
        display: None,
    });
    // The child asks for the layout a person left before the root has any of it.
    let left = DockPlacedBar {
        bar: DockTabPath::own(9),
        owner: Some(DockTabPath::own(5)),
        placement: at(DockEdge::Left),
        hidden: false,
        pane: None,
        home: None,
        display: None,
    };
    let mut updates = child_dock(child, dock, pane_tree(dock_stack(), &[5]));
    updates.push(DockUpdate::ChildRequest(DockChildRequest {
        child,
        request: DockRequest::Arrange(DockArranged {
            bars: vec![left],
            ..DockArranged::default()
        }),
    }));
    session.host().receive_dock_updates(updates);
    for _ in 0..3 {
        show_docked(&mut session, &[(View::MAIN, 6)], false);
    }
    let layout = LAYOUT
        .with(std::cell::Cell::get)
        .expect("the app made its layout");
    let state = layout.state().get_untracked();
    let bars: Vec<_> = (state.bars().into_iter())
        .map(|bar| state.bar_placement(bar))
        .collect();
    assert_eq!(bars, [Some(Placement::Beside(Edge::Left, Align::Center))]);
}
