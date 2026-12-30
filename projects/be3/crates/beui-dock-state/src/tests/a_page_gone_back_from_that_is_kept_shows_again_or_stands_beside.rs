use super::*;

/// Nothing lists a page that lies over the one shown, so none stays there.
#[test]
fn a_page_gone_back_from_that_is_kept_shows_again_or_stands_beside() {
    let [files, folder, inner] = [2, 3, 4].map(TabId::new);
    let mut state = paged(&[1, 2], &[(3, 2), (4, 3)]);
    let step = DockStep {
        from: files,
        to: inner,
    };
    state.go_back_by(step, true);
    assert_eq!(state.left_pages(), [folder, inner]);
    state.reconcile(&laid_over(&[1, 2, 4], &[(4, 3)]));
    state.cover_again(inner);
    assert_eq!(state.left_pages(), []);
    assert_eq!(state.focused_tab(), Some(inner));
    assert_eq!(state.pages_beneath(inner), [files], "the other one closed");

    // The chat keeps the focus as it shows again beside.
    state.go_back(true);
    state.show(TabId::new(1));
    state.cover_again(inner);
    assert_eq!(state.focused_tab(), Some(TabId::new(1)));
    assert_eq!(state.shown_tab(state.tab_of(files)), Some(inner));

    state.show(inner);
    state.go_back(false);
    state.stand_beside(inner);
    assert_eq!(state.left_pages(), []);
    assert_eq!(state.focused_tab(), Some(files));
    assert_eq!(state.tab_of(inner), Entry::Tab(inner));
    let pane = state.find(files).expect("the files are open").leaf;
    let tabs = [1, 2, 4].map(|tab| Entry::Tab(TabId::new(tab)));
    assert_eq!(state.entries(pane), tabs, "right after the tab it was in");
    assert_eq!(state.back_from(inner, DockMode::Stacked), None);
}
