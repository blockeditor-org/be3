use super::*;
use crate::DockMapping;

/// `inner` in the group of a dock joined in this one, beside a pane of `outer`.
fn joined(inner: &[u64], outer: &[u64]) -> DockSpec {
    let hosting = DockSpecNode::Pane(DockSpecPane {
        entries: vec![DockSpecEntry::Group {
            key: "nested".to_owned(),
            pinned: true,
            root: Box::new(pane("x/stage", inner)),
        }],
        ..pane_spec("main")
    });
    spec(split(
        "root",
        Direction::Horizontal,
        0.5,
        hosting,
        pane("editors", outer),
    ))
}

#[test]
fn a_tab_opened_beside_a_joined_dock_just_restored_is_shown() {
    let mut state = DockState::default();
    state.reconcile(&joined(&[11, 12], &[1]));
    let group = state.find_group("nested").expect("the group is open");
    let mapping = DockMapping {
        tab: &|tab| Some(tab),
        key: &|key| Some(key.to_owned()),
        group: &|_| None,
        pane: None,
    };
    let mut kept = state.subtree(group, &mapping);
    kept.show(TabId::new(11));
    kept.mark_restored();
    state.graft(group, &kept, &mapping);
    // Asked of the outer dock's host, which marks what it is to restore.
    state.mark_restored();

    state.reconcile(&joined(&[11, 12, 13], &[1, 2]));

    let shown = |tab: u64| state.active_tab(leaf_of(&state, tab));
    assert_eq!(shown(13), Some(TabId::new(11)), "the joined dock lacked 13");
    assert_eq!(shown(1), Some(TabId::new(2)), "2 was opened beside it");
    assert_eq!(state.focused_tab(), Some(TabId::new(2)));
}
