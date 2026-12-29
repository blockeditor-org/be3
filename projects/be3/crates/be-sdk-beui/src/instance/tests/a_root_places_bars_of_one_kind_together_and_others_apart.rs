use super::*;
use be_sdk_api::{
    DockAlign, DockBar, DockBarEdge, DockBarPlace, DockBarPlacement, DockChildRequest,
    DockDeclaration, DockEdge, DockRequest, DockStack, DockTabPath, DockUpdate, Vec2,
};

fn bar(tab: u64, key: &str, kind: &str) -> DockBar {
    DockBar {
        tab: DockTabPath::own(tab),
        key: key.to_owned(),
        kind: kind.to_owned(),
        owner: Some(DockTabPath::own(5)),
        placement: DockBarPlacement::Over(DockBarEdge {
            edge: DockEdge::Top,
            align: DockAlign::Center,
        }),
        size: Vec2 { x: 100.0, y: 20.0 },
        direction: be_sdk_api::DockDirection::Horizontal,
        open: false,
        pane: None,
        display: None,
    }
}

fn barred() -> DockDeclaration {
    DockDeclaration {
        bars: vec![
            bar(7, "a/canvas/tools", "canvas/tools"),
            bar(8, "b/canvas/tools", "canvas/tools"),
            bar(9, "c/deck/tools", "deck/tools"),
        ],
        ..dock_of(vec![dock_tab(5, "Stage")])
    }
}

#[test]
fn a_root_places_bars_of_one_kind_together_and_others_apart() {
    let mut session = docked_session();
    show_docked(&mut session, &[(View::MAIN, 6)], false);
    let child = session.placed_children(ViewId::MAIN)[0].child;
    dock_messages(&mut session);
    session.host().receive_dock_updates(child_dock(
        child,
        barred(),
        pane_tree(
            DockStack {
                bare: true,
                ..dock_stack()
            },
            &[5],
        ),
    ));
    show_docked(&mut session, &[(View::MAIN, 6)], false);
    show_docked(&mut session, &[(View::MAIN, 6)], false);

    session
        .host()
        .receive_dock_updates(vec![DockUpdate::ChildRequest(DockChildRequest {
            child,
            request: DockRequest::PlaceBar(DockBarPlace {
                bar: DockTabPath::own(7),
                placement: Some(DockBarPlacement::Beside(DockBarEdge {
                    edge: DockEdge::Left,
                    align: DockAlign::Center,
                })),
            }),
        })]);
    show_docked(&mut session, &[(View::MAIN, 6)], false);

    let layout = LAYOUT
        .with(std::cell::Cell::get)
        .expect("the app made its layout");
    let state = layout.state().get_untracked();
    let placements: Vec<_> = state
        .bars()
        .into_iter()
        .map(|bar| state.bar_placement(bar))
        .collect();
    use beui::dock::{DockAlign as Align, DockBarPlacement as Placement, DockEdge as Edge};
    assert_eq!(
        placements,
        vec![
            Some(Placement::Beside(Edge::Left, Align::Center)),
            Some(Placement::Beside(Edge::Left, Align::Center)),
            Some(Placement::Over(Edge::Top, beui::dock::DockAlign::Center)),
        ],
        "a bar of the same kind follows, one of the same key but another kind stays"
    );
}
