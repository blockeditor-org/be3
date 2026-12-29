use super::*;

/// The files, 1, with tabs 2 and 6 beside them. Links in 2 opened 3 and 4 in its tab, 4 in a pane of
/// its own there.
#[test]
fn a_tab_closed_is_put_back_with_its_documents_and_splits() {
    let id = TabId::new;
    let declared = |tabs: &[u64], links: &[(u64, u64)]| DockSpec {
        opens_in: linked(tabs, links).opens_in,
        ..sidebar_and_editors(&[1], tabs)
    };
    let mut state = DockState::default();
    state.reconcile(&declared(&[6], &[]));
    state.show(id(1));
    state.reconcile(&declared(&[2, 6], &[]));
    state.reconcile(&declared(&[2, 3, 6], &[(3, 2)]));
    state.reconcile(&declared(&[2, 3, 4, 6], &[(4, 3)]));
    let split = DockDrop::Split {
        leaf: leaf_of(&state, 2),
        side: Side::Right,
    };
    state.drop_tab(id(4), split);
    state.show(id(3));
    let tab = state.tab_of(id(2));
    let shape = |state: &DockState, tab: Entry| {
        let group = tab.group().expect("it holds several");
        let panes = state.tree_leaves(Tree::Group(group)).into_iter();
        let panes = panes.map(|pane| (tabs(state, state.entries(pane)), state.active_tab(pane)));
        panes.collect::<Vec<_>>()
    };
    let lay = shape(&state, tab);
    assert_eq!(lay, [(vec![2, 3], Some(id(3))), (vec![4], Some(id(4)))]);

    let parts = state.parts();
    let held = parts.iter().map(|part| part.recent_tabs());
    let held: Vec<_> = held.collect();
    assert_eq!(
        held,
        [vec![id(3), id(4), id(2)], vec![id(1)], vec![id(6)]],
        "each tab is a part, the one shown last first, with its documents in that order"
    );
    let part = DockState::from_spec(&parts[0].spec());

    state.reconcile(&declared(&[6], &[]));
    state.show(id(1));
    // Its ids are given anew, and 4 is gone since.
    let part = part.renamed(&|tab| Some(id(tab.value() + 10)));
    let back = |tabs: &[u64]| DockSpec {
        putting_back: Some(part.clone()),
        ..declared(tabs, &[])
    };
    let mut without = state.clone();
    state.reconcile(&back(&[6, 12, 13, 14]));
    let tab = state.tab_of(id(12));
    assert_eq!(
        shape(&state, tab),
        [(vec![12, 13], Some(id(13))), (vec![14], Some(id(14)))]
    );
    assert_eq!(state.focused_tab(), Some(id(13)), "shown last, it is shown");
    let holder = state.locate(tab).expect("it is open").0;
    assert_eq!(state.entries(holder)[0], Entry::Tab(id(6)), "in its pane");
    assert_eq!(
        state.back(),
        Some(DockStep {
            from: id(12),
            to: id(13)
        })
    );
    state.go_back(false);
    assert_eq!(
        left(&state),
        Some(vec![12, 13, 14]),
        "back to the files closes it, with what its links opened"
    );

    without.reconcile(&back(&[6, 12]));
    assert_eq!(
        without.tab_of(id(12)),
        Entry::Tab(id(12)),
        "with one of its documents it is that document"
    );
}
