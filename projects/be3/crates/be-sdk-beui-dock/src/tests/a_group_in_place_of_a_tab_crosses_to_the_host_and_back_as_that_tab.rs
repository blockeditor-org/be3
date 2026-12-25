use super::*;
use be_sdk_api::dock_prefix;
use beui::dock::{DockDeclaredTab, DockMode, DockSpec, DockSpecEntry, DockSpecNode, DockSpecPane};

fn own_tab(path: &DockTabPath) -> Option<TabId> {
    path.is_own().then(|| TabId::new(path.tab))
}

/// What the root hosts of a child's dock names the group the child's own child took the place of a
/// tab with, so the host can split it back into each instance's tabs.
#[test]
fn a_group_in_place_of_a_tab_crosses_to_the_host_and_back_as_that_tab() {
    let nested = ChildId(9);
    let tab = |tab: u64, title: &str| DockDeclaredTab {
        tab: TabId::new(tab),
        key: title.to_owned(),
        title: title.to_owned(),
        icon: None,
        picture: None,
        closable: true,
        back_closes: true,
        unread: 0,
        group: None,
        notice: None,
        may_fullscreen: false,
        may_hide: false,
    };
    let declare = |name: &str, held: DockDeclaredTab| {
        let declaration = DockDeclaration {
            spec: DockSpec {
                main: Some(DockSpecNode::Pane(DockSpecPane {
                    key: name.to_owned(),
                    entries: vec![DockSpecEntry::Tab(held.tab)],
                    active: 0,
                    vertical: false,
                    icons_only: false,
                    sidebar: 180.0,
                    keep: false,
                    area: None,
                    bare: true,
                    hide_empty_bar: false,
                })),
                ..DockSpec::default()
            },
            tabs: vec![held],
            dialogs: Vec::new(),
            bars: Vec::new(),
            groups: Vec::new(),
            hosts: Vec::new(),
        };
        let body = |_| BarBody {
            size: beui::vec2(160.0, 32.0),
            open: false,
        };
        declaration_to_api(&declaration, &Own, &|_| None, &body, &str::to_owned)
    };
    let mut session = declare("editors", tab(5, "Document"));
    let stage = declare("stage", tab(10, "Stage"));
    let prefix = dock_prefix("Document", [7; 16]);
    assert_eq!(session.splice(5, nested, &prefix, &stage), Ok(true));

    let mut paths = Paths::default();
    let heard = declaration_from_api(&session, &mut paths).expect("it reads");
    let [host] = &heard.hosts[..] else {
        panic!("one tab hosts a joined dock: {:?}", heard.hosts);
    };
    assert_eq!(host.tab.title, "Document");
    assert!(host.tab.closable);
    let state = DockState::from_spec(&heard.spec);
    let group = state
        .find_group(&joined_key(host.tab.tab))
        .expect("the group is keyed by the tab it took the place of");
    assert_eq!(state.stands_for(group), Some(host.tab.tab));

    let hosted = hosted_to_api(
        &DockHosted {
            tabs: state.all_tabs(),
            focused: None,
            shown: None,
            visible: Vec::new(),
            fullscreen: None,
            mode: DockMode::Tiled,
            covers: Vec::new(),
            areas: Vec::new(),
            windows: Vec::new(),
            pointed: None,
            called: None,
            state,
        },
        &paths,
    );
    let own = hosted.own(&[(nested, 5)]).expect("it splits");
    let own = hosted_from_api(&own, &mut |path| own_tab(path));
    assert_eq!(
        own.state.all_tabs(),
        [TabId::new(5)],
        "the session has its document's tab back"
    );
    let deeper = hosted
        .child(nested, &prefix)
        .expect("it splits")
        .expect("the document's editor is hosted");
    let deeper = hosted_from_api(&deeper, &mut |path| own_tab(path));
    assert_eq!(
        deeper.state.all_tabs(),
        [TabId::new(10)],
        "and the document's editor its stage"
    );
}
