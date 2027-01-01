use super::*;

/// A document (4) before the files (2) with a folder (3) over them, in a dock that is not told
/// which tabs it showed last, as one laid out again is not.
#[test]
fn a_tab_closed_shows_the_topmost_of_the_pages_behind_it() {
    let paged = paged(&[2], &[(3, 2)]);
    let mut state = DockState::from_spec(&paged.spec());
    state.reconcile(&laid_over(&[2, 3, 4], &[(3, 2)]));
    state.show(TabId::new(4));
    state.keep_recent([TabId::new(4)]);

    assert!(state.close(TabId::new(4)));
    assert_eq!(state.shown_tabs(DockMode::Tiled), [TabId::new(3)]);
    assert_eq!(state.left_pages(), [], "nothing was gone back from");
}
