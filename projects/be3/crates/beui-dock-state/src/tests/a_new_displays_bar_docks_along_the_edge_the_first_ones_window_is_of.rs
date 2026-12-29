use super::*;
use crate::DockSpecBar;

fn bar(bar: u64, home: Option<&str>) -> DockSpecBar {
    DockSpecBar {
        bar: TabId::new(bar),
        owner: None,
        placement: DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Start),
        hidden: false,
        pane: None,
        slot: None,
        home: home.map(str::to_owned),
        display: None,
    }
}

/// The window of a popped out bar is at a place on one display, which no other's bar shares.
#[test]
fn a_new_displays_bar_docks_along_the_edge_the_first_ones_window_is_of() {
    let declared = |bars| DockSpec {
        bars,
        ..spec(pane("main", &[1]))
    };
    let mut before = DockState::default();
    before.reconcile(&declared(vec![bar(20, None)]));
    let window = DockBarPlacement::Window {
        edge: DockEdge::Left,
        origin: be_lib_geometry::pos2(40.0, 60.0),
    };
    before.set_bar_placement(TabId::new(20), window);

    let mut state = before.clone();
    state.reconcile(&declared(vec![bar(20, None), bar(21, Some("beside"))]));
    state.adopt_bars(&before, &[(TabId::new(21), TabId::new(20))]);
    assert_eq!(state.bar_placement(TabId::new(20)), Some(window));
    assert_eq!(
        state.bar_placement(TabId::new(21)),
        Some(DockBarPlacement::Beside(DockEdge::Left, DockAlign::Start))
    );
}
