use super::*;
use beui::dock::{DockSpecEntry, DockSpecNode, DockSpecPane};

/// A tab whose number a joined dock's tab has got an id of the dock's own: it is back as the tab
/// declared, not as the one its id would name.
#[test]
fn a_saved_layout_knows_its_tabs_by_what_they_are_declared_as() {
    let tabs = [(2, 2), (3, 7), (4, 8)].map(|(key, tab)| (TabId::new(key), TabId::new(tab)));
    let pane = DockSpecPane {
        first_page_of: None,
        key: "main".to_owned(),
        entries: tabs.map(|(_, tab)| DockSpecEntry::Tab(tab)).to_vec(),
        active: 1,
        vertical: false,
        icons_only: false,
        sidebar: 180.0,
        keep: false,
        area: None,
        bare: false,
        hide_empty_bar: false,
    };
    let state = DockState::from_spec(&DockSpec {
        main: Some(DockSpecNode::Pane(pane)),
        ..DockSpec::default()
    });

    let saved = SavedDockLayout::of(&DockingSnapshot::new(state, tabs));
    let bytes = be_wasm_schema::encode(&saved).expect("a saved layout encodes");
    let back: SavedDockLayout = be_wasm_schema::decode(&bytes).expect("and reads back");
    let back = back.snapshot();
    let keys: Vec<(TabId, TabId)> = back.keys().map(|(key, tab)| (*key, tab)).collect();
    assert_eq!(keys, tabs);
    assert_eq!(back.state().all_tabs(), tabs.map(|(_, tab)| tab));
}
