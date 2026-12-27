use super::*;

#[test]
fn a_document_whose_opener_was_closed_or_that_was_moved_beside_it_still_goes_back() {
    let mut state = DockState::default();
    state.reconcile(&linked(&[9], &[]));
    state.reconcile(&linked(&[9, 1], &[]));
    state.reconcile(&linked(&[9, 1, 3], &[(3, 1)]));
    let mut split = state.clone();

    state.reconcile(&linked(&[9, 3], &[(3, 1)]));
    let step = state.back().expect("its opener was opened from the files");
    assert_eq!(step.from, TabId::new(9));
    assert!(!state.stays_going_back(step));

    let leaf = leaf_of(&split, 1);
    split.drop_tab(
        TabId::new(3),
        DockDrop::Split {
            leaf,
            side: Side::Right,
        },
    );
    assert_ne!(leaf_of(&split, 3), leaf_of(&split, 1));
    let step = split.back().expect("it still goes back to its opener");
    assert_eq!(step.from, TabId::new(1));
    assert!(split.stays_going_back(step), "both show in the one tab");
}
