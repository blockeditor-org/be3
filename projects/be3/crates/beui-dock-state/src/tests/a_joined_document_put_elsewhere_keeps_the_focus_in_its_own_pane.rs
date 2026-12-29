use super::*;

/// The pane a joined document lands in shows its group, not a page: the focus goes on into the group.
#[test]
fn a_joined_document_put_elsewhere_keeps_the_focus_in_its_own_pane() {
    let (state, leaf, group) = beside_a_pinned_group(&[10]);
    let joined = Entry::Group(group);
    let one = Entry::Tab(TabId::new(1));
    let end = state.entries(leaf).len();
    for drop in [
        DockDrop::Group { leaf, onto: one },
        DockDrop::Within {
            leaf,
            onto: one,
            side: Side::Right,
        },
        DockDrop::Split {
            leaf,
            side: Side::Right,
        },
        DockDrop::Tab { leaf, index: end },
    ] {
        let mut state = state.clone();
        state.show(TabId::new(1));
        assert_eq!(state.focused_tab(), Some(TabId::new(1)));
        state.drop_entry(joined, drop);
        assert_eq!(state.focused_tab(), Some(TabId::new(10)), "{drop:?}");
    }
}
