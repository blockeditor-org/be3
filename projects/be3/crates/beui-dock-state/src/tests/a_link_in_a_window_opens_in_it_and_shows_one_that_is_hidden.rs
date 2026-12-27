use super::*;

/// The document 2 has a window of its own. Its link opens 3 in that window, and one in 1 shows the
/// window again where it was hidden.
#[test]
fn a_link_in_a_window_opens_in_it_and_shows_one_that_is_hidden() {
    let declared = |tabs: &[u64], links: &[(u64, u64)]| {
        let mut spec = linked(tabs, links);
        spec.windows.push(DockSpecWindow {
            key: "window".to_owned(),
            opens: DockWindowOpening::At(Rect::from_min_size(
                Pos2::new(40.0, 30.0),
                Vec2::new(320.0, 240.0),
            )),
            placed: None,
            hidden: true,
            root: Some(pane("window", &[2])),
        });
        spec
    };
    let [notes, window, opened] = [1, 2, 3].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&declared(&[1], &[]));
    state.show(notes);
    assert!(state.is_tab_hidden(window));
    state.open_from(window, notes);
    assert!(!state.is_tab_hidden(window));
    let step = state.back().expect("back goes to the link");
    assert_eq!((step.from, state.stays_going_back(step)), (notes, true));

    state.reconcile(&declared(&[1, 3], &[(3, 2)]));
    assert_eq!(state.focused_tab(), Some(opened));
    assert_eq!(state.top_entry(opened), state.top_entry(window));
    assert!(state.in_window(opened));
}
