use super::*;

/// Nothing lists a page that lies over the one shown, so none stays there.
#[test]
fn a_page_back_leaves_open_stands_beside_with_what_it_opened() {
    let [files, folder, inner, linked] = [2, 3, 4, 5].map(TabId::new);
    let mut state = paged(&[1, 2], &[(3, 2)]);
    let mut spec = laid_over(&[1, 2, 3, 5], &[(3, 2)]);
    spec.opens_in.insert(linked, DockOpensIn::After(folder));
    state.reconcile(&spec);
    state.show(folder);
    let mut spec = laid_over(&[1, 2, 3, 5, 4], &[(3, 2), (4, 3)]);
    spec.opens_in.insert(linked, DockOpensIn::After(folder));
    state.reconcile(&spec);

    let step = DockStep {
        from: files,
        to: inner,
    };
    assert_eq!(state.page_left(step), inner);
    let left = |closes: &dyn Fn(TabId) -> bool| state.left_going_back(step, closes);
    assert_eq!(left(&|_| true), [(linked, vec![linked])]);
    assert_eq!(left(&|page| page != folder), [], "its opener stays");

    state.go_back_by(step, true);
    assert_eq!(state.left_pages(), [folder, inner]);
    state.stand_beside(folder);
    assert_eq!(state.left_pages(), [inner]);
    assert_eq!(state.focused_tab(), Some(files));
    assert_eq!(state.tab_of(folder), Entry::Tab(folder));
    assert_eq!(state.back_from(folder, DockMode::Stacked), None);
}
