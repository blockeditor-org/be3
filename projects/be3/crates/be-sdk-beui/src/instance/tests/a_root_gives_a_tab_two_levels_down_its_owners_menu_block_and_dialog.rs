use super::*;
use be_sdk_api::shell_types::{ActionOf, DockedTab, ShellMessage};
use be_sdk_api::{
    ChildContent, ChildId, DockDeclaration, DockDeclaredChild, DockDialog, DockItem, DockItemKind,
    DockPane, DockTab, DockTabPath, DockTree, DockUpdate, MenuAction, MenuEntry, Vec2, ViewState,
    dock_prefix,
};
use beui::reactive::untrack;
use beui::styled::menu_action;

const NESTED: Uuid = Uuid::from_u128(0x77);
const NESTED_CHILD: ChildId = ChildId(40);

fn one(key: &str, tab: u64, menu: &[&str]) -> DockDeclaration {
    let named = |id: &&str| {
        MenuEntry::Action(MenuAction {
            id: (*id).to_owned(),
            ..MenuAction::default()
        })
    };
    let action = |id: &&str| be_sdk_api::Action {
        id: (*id).to_owned(),
        label: (*id).to_owned(),
        enabled: true,
        ..Default::default()
    };
    let view = ViewState {
        actions: menu.iter().map(action).collect(),
        menu: menu.iter().map(named).collect(),
    };
    DockDeclaration {
        tree: DockTree {
            items: vec![
                DockItem {
                    depth: 0,
                    kind: DockItemKind::Pane(DockPane {
                        key: key.to_owned(),
                        active: None,
                        vertical: false,
                        icons_only: false,
                        sidebar: 180.0,
                        keep: false,
                        area: None,
                        empty: None,
                        bare: false,
                        hide_empty_bar: false,
                    }),
                },
                DockItem {
                    depth: 1,
                    kind: DockItemKind::Tab(DockTabPath::own(tab)),
                },
            ],
            focus: None,
        },
        root: None,
        tabs: vec![DockTab {
            tab: DockTabPath::own(tab),
            key: tab.to_string(),
            title: key.to_owned(),
            glyph: String::new(),
            closable: false,
            back_closes: true,
            unread: 0,
            group: None,
            notice: None,
            picture: None,
            may_fullscreen: false,
            may_hide: false,
            view,
        }],
        dialogs: Vec::new(),
        bars: Vec::new(),
    }
}

#[test]
fn a_root_gives_a_tab_two_levels_down_its_owners_menu_block_and_dialog() {
    let mut session = docked_session();
    show_docked(&mut session, &[(View::MAIN, 0)], false);
    let child = session.placed_children(ViewId::MAIN)[0].child;
    dock_messages(&mut session);

    let mut deep = one("deep", 7, &["deep.act"]);
    deep.dialogs.push(DockDialog {
        tab: DockTabPath::own(8),
        parent: DockTabPath::own(7),
        title: "Deep dialog".to_owned(),
        glyph: String::new(),
        size: Vec2 { x: 160.0, y: 90.0 },
        modal: false,
        dismiss_on_outside_press: false,
        notice: None,
        closable: true,
    });
    let mut middle = one("middle", 6, &[]);
    let prefix = dock_prefix("6", NESTED.into_bytes());
    assert_eq!(middle.splice(6, NESTED_CHILD, &prefix, &deep), Ok(true));
    session
        .host()
        .receive_dock_updates(vec![DockUpdate::Child(DockDeclaredChild {
            child,
            declaration: Some(middle),
            epoch: 1,
        })]);
    for _ in 0..3 {
        show_docked(&mut session, &[(View::MAIN, 0)], false);
    }

    let deep_tab = DockTabPath {
        via: vec![NESTED_CHILD],
        tab: 7,
    };
    let tabs = DOCK_TABS.with(|tabs| tabs.borrow().clone());
    let (owner, menu) = tabs
        .iter()
        .rev()
        .find(|(owner, _)| owner.is_some())
        .copied()
        .expect("the root frames the tab two levels down");
    assert_eq!(
        owner,
        Some(NESTED),
        "the tab carries the block that owns it, not the child that placed it"
    );
    let action = menu_action(&menu.get_untracked(), "deep.act")
        .expect("the tab two levels down carries its owner's menu");
    session.host().take_told();
    untrack(|| action.run());
    let runs: Vec<_> = session
        .host()
        .take_told()
        .into_iter()
        .filter_map(|message| match message {
            ShellMessage::RunAction(run) => Some((run.of, run.id)),
            _ => None,
        })
        .collect();
    assert_eq!(
        runs,
        [(
            ActionOf::DockTab(DockedTab {
                child,
                tab: deep_tab.clone()
            }),
            "deep.act".to_owned()
        )],
        "a pick goes to the tab's owner through the child"
    );

    let bodies: Vec<_> = session
        .placed_children(ViewId::MAIN)
        .iter()
        .filter_map(|placed| match &placed.content {
            ChildContent::DockTab(tab) => Some(tab.clone()),
            _ => None,
        })
        .collect();
    assert!(
        bodies.contains(&deep_tab.clone().through(child)),
        "the deep tab's body is placed: {bodies:?}"
    );
    assert!(
        bodies.contains(
            &DockTabPath {
                via: vec![NESTED_CHILD],
                tab: 8,
            }
            .through(child)
        ),
        "the deep dock's dialog is presented by the root, its body placed: {bodies:?}"
    );
}
