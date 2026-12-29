use super::*;
use be_sdk_api::dock_prefix;
use beui::dock::DockMode;
use uuid::Uuid;

/// What the root hosts of a child's dock names the group the child's own child took the place of a
/// tab with, so the host can split it back into each instance's tabs.
#[test]
fn a_group_in_place_of_a_tab_crosses_to_the_host_and_back_as_that_tab() {
    let nested = ChildId(9);
    // Both call their pane the same: each means its own.
    let declare = |held: DockDeclaredTab| {
        let entry = DockSpecEntry::Tab(held.tab);
        let bare = DockSpecPane {
            bare: true,
            ..pane("main", vec![entry])
        };
        declaration(DockSpecNode::Pane(bare), vec![held])
    };
    let session = declare(declared(5, "Document"));
    let stage = declare(declared(10, "Stage"));
    let trees = [
        child_tree(1, &[], 0, &session),
        child_tree(2, &[nested], 5, &stage),
    ];
    let mut both = looks(&session);
    let prefix = dock_prefix("Document", Uuid::from_bytes([2; 16]));
    assert!(both.splice(5, nested, &prefix, &looks(&stage), None));

    let mut paths = Paths::default();
    let mut names = Names::default();
    let mut made = Trees::new(&trees, &both, &mut paths, &mut names);
    let spec = made.spec(None);
    let split = made.split(&spec);
    for (held, of) in trees.iter().zip([&session, &stage]) {
        let mut own = nodes(of);
        own.retain(|node| !matches!(node.kind, api::DockNodeKind::View(_)));
        assert_eq!(split[&held.joined.tree], own, "each has its own back");
    }
    assert_eq!(made.changes(&BTreeMap::new(), &split), [], "as it was");

    let heard = declaration_from_api(&both, spec, Vec::new(), &mut paths);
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

    let hosted = DockHosted {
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
        carried: None,
        unturned: Vec::new(),
        state,
    };
    let hosted = hosted_to_api(&hosted, &|tab| paths.path(tab));
    let own = hosted.own(&[(nested, 5)]);
    assert_eq!(
        own.tabs,
        [DockTabPath::own(5)],
        "the session has its document's tab back"
    );
    let deeper = hosted.child(nested).expect("its editor is hosted");
    assert_eq!(
        deeper.tabs,
        [DockTabPath::own(10)],
        "and the document's editor its stage"
    );
}
