use super::*;

#[test]
fn a_document_open_before_a_link_to_it_stays_open_going_back() {
    let [notes, before] = [1, 2].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&spec(pane("main", &[1, 2])));
    state.show(notes);
    state.open(before);
    let step = state.back().expect("the link opened it");
    assert!(state.stays_going_back(step), "it was open before");
    let kept = DockState::from_spec(&state.spec());
    assert!(kept.stays_going_back(step), "also once the layout is kept");

    state.go_back(false);
    state.reconcile(&spec(pane("main", &[1, 2, 3])));
    let step = state.back().expect("it was opened from the one shown");
    assert_eq!(step.from, notes);
    assert!(!state.stays_going_back(step), "opened just now, it goes");
    state.show(notes);
    state.open(step.to);
    assert!(
        state.stays_going_back(step),
        "gone back from by hand and opened again, it was open before"
    );
}
