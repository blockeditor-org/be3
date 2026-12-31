use super::*;
use be_sdk_api::{ChildTree, DockNodeId};
use beui::dock::{
    DockDeclaredTab, DockGroupKind, DockSpec, DockSpecEntry, DockSpecNode, DockSpecPane,
    DockSpecWindow, DockWindowOpening, SplitSize, joined_key,
};
use beui::{Rect, pos2, vec2};

mod a_docks_layout_is_its_tree_and_back;
mod a_group_in_place_of_a_tab_crosses_to_the_host_and_back_as_that_tab;
mod a_groups_title_travels_to_the_host_and_back;
mod a_kept_dock_is_kept_again_with_more_that_was_made;
mod a_panel_beside_a_documents_page_stands_aside_of_it;
mod a_tab_closed_before_its_owner_took_it_out_of_the_tree_leaves_that_as_it_is;
mod a_tab_gone_before_the_dock_in_its_place_leaves_that_in_the_tree;
mod a_tab_gone_from_a_split_leaves_the_pane_beside_it_in_its_place;
mod what_a_child_opened_from_its_bar_counts_as_open_over_it;
mod what_a_tab_says_and_where_its_window_is_travel_to_the_host_and_back;
mod what_the_user_does_with_docks_joined_in_docks_is_in_their_trees;

fn pane(key: &str, entries: Vec<DockSpecEntry>) -> DockSpecPane {
    DockSpecPane {
        key: key.to_owned(),
        entries,
        active: 0,
        vertical: false,
        icons_only: false,
        sidebar: 180.0,
        keep: false,
        area: None,
        bare: false,
        hide_empty_bar: false,
        first_page_of: None,
    }
}

fn tab(tab: u64) -> DockSpecEntry {
    DockSpecEntry::Tab(TabId::new(tab))
}

fn declared(tab: u64, title: &str) -> DockDeclaredTab {
    DockDeclaredTab {
        tab: TabId::new(tab),
        key: title.to_owned(),
        title: title.to_owned(),
        icon: None,
        picture: None,
        closable: true,
        adds: false,
        may_rename: false,
        back_closes: true,
        path: Vec::new(),
        unread: 0,
        group: None,
        notice: None,
        may_fullscreen: false,
        may_hide: false,
    }
}

fn declaration(main: DockSpecNode, tabs: Vec<DockDeclaredTab>) -> DockDeclaration {
    DockDeclaration {
        closed: Vec::new(),
        lifted: Vec::new(),
        spec: DockSpec {
            main: Some(main),
            ..DockSpec::default()
        },
        tabs,
        dialogs: Vec::new(),
        bars: Vec::new(),
        groups: Vec::new(),
        hosts: Vec::new(),
        arranged: None,
    }
}

fn keys(declaration: &DockDeclaration) -> TabKeys {
    let tabs = declaration.described();
    tabs.map(|tab| (tab.tab, tab.key.clone())).collect()
}

fn looks(declaration: &DockDeclaration) -> api::DockDeclaration {
    let body = |_| BarBody::default();
    declaration_to_api(declaration, &keys(declaration), &body)
}

fn nodes(declaration: &DockDeclaration) -> Vec<DockTreeNode> {
    let state = DockState::from_spec(&declaration.spec);
    own_edit(
        &[],
        &TabKeys::default(),
        &keys(declaration),
        &state,
        true,
        &|_| None,
        &|_| None,
    )
    .0
}

/// The layout tree numbered `tree` of the dock `declaration` declares, joined in place of the tab
/// `tab` of the one `owner` leads to but its last step.
fn child_tree(tree: u64, owner: &[ChildId], tab: u64, declaration: &DockDeclaration) -> ChildTree {
    let mut held = api::HeldTree::default();
    held.change(nodes(declaration), Vec::new()).expect("a tree");
    ChildTree {
        joined: api::DockJoined {
            child: ChildId(1),
            tree,
            owner: owner.to_vec(),
            tab,
            block: uuid::Uuid::from_bytes([tree as u8; 16]),
        },
        tree: held,
    }
}
