use super::*;
use be_sdk_api::{
    DockAlign, DockBar, DockBarEdge, DockBarPlacement, DockDeclaration, DockDeclaredChild,
    DockEdge, DockHold, DockItem, DockItemKind, DockMessage, DockPane, DockTab, DockTabPath,
    DockTree, DockUpdate, Vec2,
};

fn declared() -> DockDeclaration {
    DockDeclaration {
        tree: DockTree {
            items: vec![
                DockItem {
                    depth: 0,
                    kind: DockItemKind::Pane(DockPane {
                        key: "stage".to_owned(),
                        active: None,
                        vertical: false,
                        icons_only: false,
                        sidebar: 180.0,
                        keep: false,
                        area: None,
                        empty: None,
                        bare: true,
                        hide_empty_bar: false,
                    }),
                },
                DockItem {
                    depth: 1,
                    kind: DockItemKind::Tab(DockTabPath::own(5)),
                },
            ],
            focus: None,
        },
        root: None,
        tabs: vec![DockTab {
            tab: DockTabPath::own(5),
            key: "5".to_owned(),
            title: "Stage".to_owned(),
            glyph: String::new(),
            closable: false,
            back_closes: true,
            unread: 0,
            group: None,
            notice: None,
            picture: None,
            may_fullscreen: false,
            may_hide: false,
            view: Default::default(),
        }],
        dialogs: Vec::new(),
        bars: vec![DockBar {
            tab: DockTabPath::own(9),
            key: "apps".to_owned(),
            kind: "desktop/apps".to_owned(),
            owner: None,
            placement: DockBarPlacement::Beside(DockBarEdge {
                edge: DockEdge::Bottom,
                align: DockAlign::Center,
            }),
            size: Vec2 { x: 100.0, y: 20.0 },
            open: false,
            pane: None,
            display: None,
        }],
    }
}

#[test]
fn a_root_gives_a_joined_editors_dock_bar_to_the_tab_hosting_it() {
    let mut session = docked_session();
    show_docked(&mut session, &[(View::MAIN, 6)], false);
    let child = session.placed_children(ViewId::MAIN)[0].child;
    dock_messages(&mut session);
    session
        .host()
        .receive_dock_updates(vec![DockUpdate::Child(DockDeclaredChild {
            child,
            declaration: Some(declared()),
            epoch: 1,
        })]);
    show_docked(&mut session, &[(View::MAIN, 6)], false);
    show_docked(&mut session, &[(View::MAIN, 6)], false);

    let layout = LAYOUT
        .with(std::cell::Cell::get)
        .expect("the app made its layout");
    let state = layout.state().get_untracked();
    let bars = state.bars();
    let [bar] = bars.as_slice() else {
        panic!("the root holds the child's one bar");
    };
    assert!(
        state.bars_of(None).is_empty(),
        "a joined editor's own bar is not the root dock's"
    );
    assert_eq!(
        state.bar_placement(*bar),
        Some(beui::dock::DockBarPlacement::Beside(
            beui::dock::DockEdge::Bottom,
            beui::dock::DockAlign::Center,
        ))
    );
    let hosted = dock_messages(&mut session)
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Host(host) => match host.hold {
                DockHold::Hosted(hosted) => Some(hosted),
                _ => None,
            },
            _ => None,
        })
        .next_back()
        .expect("the root hosts its child");
    assert_eq!(hosted.layout.bars.len(), 1);
    assert_eq!(hosted.layout.bars[0].bar, DockTabPath::own(9));
    assert_eq!(
        hosted.layout.bars[0].owner, None,
        "the child hears its bar back as its dock's own"
    );
}
