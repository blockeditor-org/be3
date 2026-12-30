use super::*;

fn in_pane(state: &DockState, page: TabId) -> Option<DockStep> {
    state.back_from(page, DockMode::Tiled)
}

/// The page left closes either way, and so does one between it and the one gone to.
#[test]
fn back_from_a_page_uncovers_the_one_beneath_and_a_jump_goes_back_to_where_it_was_made() {
    let step = |from, to| DockStep {
        from: TabId::new(from),
        to: TabId::new(to),
    };
    let [files, folder, inner] = [2, 3, 4].map(TabId::new);
    let mut state = paged(&[1, 2], &[(3, 2), (4, 3)]);
    assert_eq!(state.back(), Some(step(3, 4)));
    assert_eq!(in_pane(&state, inner), Some(step(3, 4)));
    assert_eq!(
        left(&state),
        Some(vec![]),
        "the page itself is left over the other"
    );

    // A pick of the first in the path.
    let picked = step(2, 4);
    state.go_back_by(picked, true);
    assert_eq!(state.focused_tab(), Some(files));
    assert_eq!(state.left_pages(), [folder, inner], "until they are closed");
    state.reconcile(&laid_over(&[1, 2], &[]));
    assert_eq!(state.tab_of(files), Entry::Tab(files));
    assert_eq!(state.focused_tab(), Some(files));
    assert_eq!((state.back(), in_pane(&state, files)), (None, None));

    // The chat, which has the focus, links to a folder, which goes over the files.
    state.show(TabId::new(1));
    state.reconcile(&laid_over(&[1, 2, 5], &[(5, 2)]));
    let jumped = TabId::new(5);
    assert_eq!(state.focused_tab(), Some(jumped));
    assert_eq!(
        state.back(),
        Some(step(1, 5)),
        "a phone shows the chat again"
    );
    assert_eq!(
        in_pane(&state, jumped),
        Some(step(2, 5)),
        "beside it, the pane goes on"
    );
    assert_eq!(left(&state), Some(vec![]));
    state.go_back(true);
    assert_eq!(state.focused_tab(), Some(TabId::new(1)));
    assert_eq!(state.left_pages(), [jumped]);
    let files_tab = state.tab_of(files);
    assert_eq!(
        state.shown_tab(files_tab),
        Some(files),
        "uncovered meanwhile"
    );
    // Another opens over the files before the one left closes.
    state.show(files);
    state.reconcile(&laid_over(&[1, 2, 5, 6], &[(5, 2), (6, 2)]));
    assert_eq!(state.pages_beneath(TabId::new(6)), [files]);
    assert_eq!(state.left_pages(), [jumped]);

    // Whatever closes the one shown, the one beneath takes its place.
    state.show(TabId::new(1));
    state.show(TabId::new(6));
    state.reconcile(&laid_over(&[1, 2], &[]));
    assert_eq!(state.focused_tab(), Some(files));
}
