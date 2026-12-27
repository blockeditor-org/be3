use super::*;

#[test]
fn a_page_gone_back_from_that_stays_open_has_no_back_any_more() {
    let [files, a, settings, b] = [1, 2, 3, 4].map(TabId::new);
    let mut state = DockState::default();
    for tabs in [&[1][..], &[1, 2], &[1, 2, 3]] {
        state.reconcile(&spec(pane("main", tabs)));
    }
    assert_eq!(
        state.go_back(false),
        Some(DockStep {
            from: a,
            to: settings
        })
    );
    state.show(settings);
    assert_eq!(state.back(), None, "whoever switched to it goes nowhere");

    state.show(a);
    state.open(settings);
    state.reconcile(&spec(pane("main", &[1, 2, 3, 4])));
    let way = state.way_back(a).expect("the document opened the settings");
    state.shorten(&way);
    assert_eq!(state.back(), Some(DockStep { from: a, to: b }));
    state.show(settings);
    assert_eq!(state.back(), None, "nor from one gone back past");
    state.show(a);
    assert_eq!(state.back(), Some(DockStep { from: files, to: a }));
}
