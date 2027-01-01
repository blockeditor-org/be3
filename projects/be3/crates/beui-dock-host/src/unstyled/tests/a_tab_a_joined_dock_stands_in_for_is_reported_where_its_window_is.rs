use super::*;
use beui_dock::DockWindowPlace;
use beui_dock_state::{DockSpecEntry, DockSpecNode, DockSpecPane, joined_key};

#[test]
fn a_tab_a_joined_dock_stands_in_for_is_reported_where_its_window_is() {
    let _root = RootScope::new();
    let tab = TabId::new;
    let mut state = DockState::new([tab(1)]);
    let rect = Rect::from_min_size(Pos2::new(700.0, 100.0), Vec2::new(200.0, 100.0));
    state.open_window(rect, vec![tab(2)]);
    let stage = DockSpecNode::Pane(DockSpecPane {
        first_page_of: None,
        key: "stage".to_owned(),
        entries: vec![DockSpecEntry::Tab(tab(5))],
        active: 0,
        vertical: false,
        icons_only: false,
        sidebar: SIDEBAR_WIDTH,
        keep: false,
        area: None,
        bare: false,
        hide_empty_bar: false,
    });
    state.host_group(tab(2), &joined_key(tab(2)), &stage, None);
    let layout = DockHostLayout::new();
    layout.restore(state);
    let whole = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 800.0));
    layout.set_displays(displays([whole]));
    let place = DockWindowPlace::At { rect, display: 0 };
    assert_eq!(
        layout.window_places(),
        [(tab(5), place), (tab(2), place)],
        "the joined dock's tab, and the one it took the place of"
    );
}
