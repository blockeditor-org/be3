use super::*;
use crate::joined_key;

#[test]
fn a_joined_docks_tab_moved_out_closes_with_its_dock() {
    let host = TabId::new(10);
    let alone = sidebar_and_editors(&[1], &[10, 11]);
    let mut joined = sidebar_and_editors(&[1], &[]);
    let Some(DockSpecNode::Split { second, .. }) = &mut joined.main else {
        panic!("the spec is a split");
    };
    let DockSpecNode::Pane(editors) = &mut **second else {
        panic!("the editors are a pane");
    };
    editors.entries = vec![
        DockSpecEntry::Group {
            key: joined_key(host),
            kind: DockGroupKind::Pinned,
            root: Box::new(pane("joined:10/panels", &[20, 21])),
        },
        DockSpecEntry::Tab(TabId::new(11)),
    ];
    let mut state = DockState::default();
    state.reconcile(&joined);
    state.set_locked(DockLock::Group(joined_key(host)), false);
    state.drop_tab(
        TabId::new(21),
        DockDrop::Window {
            pos: Pos2::new(40.0, 40.0),
        },
    );
    assert_eq!(state.windows().len(), 1);

    let group = state.hosted_by(host).expect("the dock is joined");
    state.unhost_group(group, host);
    state.reconcile(&alone);

    assert!(!state.contains(TabId::new(21)));
    assert!(state.windows().is_empty(), "its window goes with it");
}
