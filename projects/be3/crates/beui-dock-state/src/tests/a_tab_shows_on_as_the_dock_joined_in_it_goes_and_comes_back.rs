use super::*;

/// The app of what a tab shows stopped, and started again, while a panel had the keyboard: the tab
/// is still the one shown last once the panel closes.
#[test]
fn a_tab_shows_on_as_the_dock_joined_in_it_goes_and_comes_back() {
    let [files, document, panel] = [1, 2, 3].map(TabId::new);
    let mut spec = spec(pane("editors", &[1, 2]));
    let mut state = DockState::default();
    state.reconcile(&spec);
    state.show(files);
    state.show(document);
    spec.windows.push(DockSpecWindow {
        key: "panel".to_owned(),
        opens: DockWindowOpening::At(Rect::from_min_size(
            Pos2::new(40.0, 40.0),
            Vec2::new(200.0, 100.0),
        )),
        placed: None,
        hidden: false,
        root: Some(pane("panel", &[3])),
    });
    state.reconcile(&spec);
    state.show(panel);
    let hosts = [(document, inner(2), None)];
    let shows = |state: &DockState| {
        let entry = state.active_entry(leaf_of(state, 1))?;
        state.joined_entry(entry).tab()
    };
    for hosts in [&hosts[..], &[], &hosts, &[]] {
        state.host_docks(hosts);
        let mut closed = state.clone();
        assert!(closed.close(panel));
        assert_eq!(shows(&closed), Some(document), "{hosts:?}");
    }
}
