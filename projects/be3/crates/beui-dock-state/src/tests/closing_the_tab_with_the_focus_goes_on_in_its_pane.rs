use super::*;

/// Files, beside the pane of three documents, was used after two of them: closing the one with the
/// focus goes to the document used last all the same, and to Files only once none is left.
#[test]
fn closing_the_tab_with_the_focus_goes_on_in_its_pane() {
    let [files, one, two, three] = [1, 2, 3, 4].map(TabId::new);
    let mut state = DockState::new([files]);
    let leaf = state.leaves(state.main())[0];
    state.split(leaf, Side::Right, 0.5, vec![one, two, three]);
    for tab in [one, two, files, three] {
        state.show(tab);
    }
    for next in [two, one, files] {
        let shown = state.focused_tab().expect("a tab has the focus");
        assert!(state.close(shown));
        assert_eq!(state.focused_tab(), Some(next));
    }
}
