use super::*;
use crate::{DockSpec, DockSpecEntry, DockSpecNode, DockSpecPane, DockSpecWindow};
use be_lib_geometry::Direction;

mod a_bar_keeps_its_placement_wherever_its_tab_goes;
mod a_bare_pane_shows_its_one_tab_and_takes_no_other;
mod a_bare_pane_with_the_focus_lights_the_bar_around_it;
mod a_closed_tab_hands_on_what_it_was_opened_from;
mod a_dock_bar_belongs_to_the_dock_and_shows_with_every_tab;
mod a_dock_joining_through_an_emptied_pane_of_a_group_lands_in_that_pane;
mod a_document_a_link_opens_goes_beside_one_with_a_dock_of_its_own;
mod a_document_a_link_opens_is_added_to_the_tab_of_the_one_it_was_in;
mod a_document_added_to_a_tab_by_who_lays_the_dock_out_is_shown_by_who_shows_it;
mod a_document_closed_beside_another_of_its_tab_leaves_that_tab_shown;
mod a_document_open_before_a_link_to_it_stays_open_going_back;
mod a_document_opened_beside_a_tab_of_several_is_a_tab_of_its_own;
mod a_document_put_on_a_half_shows_together_with_the_one_shown;
mod a_document_whose_dock_is_joined_groups_as_any_other;
mod a_document_whose_opener_was_closed_or_that_was_moved_beside_it_still_goes_back;
mod a_drop_beside_a_tabs_only_document_splits_inside_the_tab;
mod a_first_page_is_the_bottom_of_its_tab_only_where_one_tab_shows_at_a_time;
mod a_first_page_leaves_what_it_stands_beside_room_and_keeps_its_width;
mod a_fixed_half_keeps_its_width_when_the_dock_resizes;
mod a_fullscreen_tab_closed_and_opened_again_comes_back_in_its_pane;
mod a_group_cannot_be_dropped_inside_itself;
mod a_group_left_with_one_tab_becomes_that_tab_again;
mod a_groups_subtree_grafted_back_keeps_its_panes_and_their_keys;
mod a_half_stays_beside_the_page_gone_to_in_the_other_and_no_other;
mod a_hidden_bar_is_not_shown_and_is_kept_with_the_layout;
mod a_hosting_tabs_bars_are_around_the_whole_dock_joined_in_its_place;
mod a_joined_docks_tab_moved_out_closes_with_its_dock;
mod a_joined_document_put_elsewhere_keeps_the_focus_in_its_own_pane;
mod a_joined_stages_tab_keys_walk_the_pane_its_group_stands_in;
mod a_joined_tabs_bar_shows_the_menus_of_every_tab_hosting_it;
mod a_kept_pane_added_in_the_code_splits_off_its_sibling;
mod a_layout_built_anew_goes_on_as_the_one_held;
mod a_layout_with_bars_reads_back_from_its_spec;
mod a_link_in_a_window_opens_in_it_and_shows_one_that_is_hidden;
mod a_locked_area_inside_a_pinned_group_keeps_the_groups_other_tabs_out;
mod a_locked_area_takes_no_tab_but_a_pane_beside_it;
mod a_locked_groups_tabs_stay_in_it_until_it_is_unlocked;
mod a_locked_pane_inside_a_pinned_group_keeps_its_tabs_in_its_area;
mod a_locked_tab_cannot_float_into_a_window;
mod a_locked_tab_dropped_outside_its_area_stays_put;
mod a_locked_tab_split_off_inside_its_area_takes_the_area_with_it;
mod a_new_displays_bar_docks_along_the_edge_the_first_ones_window_is_of;
mod a_page_back_leaves_open_stands_beside_with_what_it_opened;
mod a_page_gone_back_from_that_stays_open_has_no_back_any_more;
mod a_page_lies_over_a_document_with_a_dock_of_its_own;
mod a_page_over_an_editor_with_a_stage_goes_back_to_it_on_a_phone;
mod a_pane_dropped_beside_a_tabs_only_document_goes_into_the_tab;
mod a_pane_whose_tabs_were_all_missing_shows_the_one_declared_first;
mod a_pane_with_an_empty_view_stays_when_its_last_tab_leaves;
mod a_panel_counts_as_its_editor_for_the_switch;
mod a_part_the_user_made_keeps_its_key_in_a_joined_dock_and_across_runs;
mod a_pinned_group_carries_its_pinned_tabs_wherever_it_goes;
mod a_pinned_group_holding_a_locked_pane_pops_out_with_it;
mod a_pinned_group_in_the_code_keeps_its_tabs_home;
mod a_pinned_group_keeps_its_last_tab_and_survives_being_emptied;
mod a_pinned_group_only_takes_the_tabs_that_live_in_it;
mod a_see_through_tab_stays_on_the_main_surface;
mod a_side_pane_counts_as_its_document_for_a_swipe_and_the_switch;
mod a_side_pane_goes_by_its_documents_stage_and_closes_going_back;
mod a_spec_read_from_a_state_rebuilds_the_same_state;
mod a_spec_seeds_the_layout_it_describes;
mod a_split_divides_its_area_between_the_panes_and_the_handle;
mod a_split_follows_the_code_until_the_user_moves_it;
mod a_split_leaves_each_pane_room_for_its_tab_bar;
mod a_stage_stands_in_for_the_tab_of_every_joined_dock_around_it;
mod a_subtree_names_where_its_moved_out_tabs_went_and_grafting_puts_them_back;
mod a_switcher_lists_a_tab_and_its_first_page_as_one;
mod a_tab_a_kept_layout_lacks_stays_behind_the_one_shown;
mod a_tab_alone_in_its_pane_keeps_its_documents;
mod a_tab_beside_a_document_opens_in_a_side_pane_of_its_tab;
mod a_tab_closed_from_beside_a_first_page_shows_the_one_shown_before_it;
mod a_tab_closed_is_put_back_with_its_documents_and_splits;
mod a_tab_closed_outside_its_area_comes_back_in_it;
mod a_tab_closed_shows_the_topmost_of_the_pages_behind_it;
mod a_tab_closed_while_switching_leaves_the_switch;
mod a_tab_declared_in_a_window_that_is_not_open_opens_the_window;
mod a_tab_declared_later_in_a_locked_pane_is_locked_to_its_area;
mod a_tab_declared_later_joins_its_pane_after_its_declared_neighbour;
mod a_tab_dropped_on_another_tab_bar_lands_at_the_place_it_was_dropped;
mod a_tab_hosting_a_dock_becomes_a_pinned_group_in_its_place;
mod a_tab_hosting_one_bare_pane_stays_locked_in_its_area;
mod a_tab_never_holds_another_tab;
mod a_tab_of_an_unlocked_area_lands_where_it_is_dropped_and_is_held_where_it_locks;
mod a_tab_opened_beside_a_joined_dock_just_restored_is_shown;
mod a_tab_shown_another_way_starts_a_new_walk;
mod a_tab_shows_on_as_the_dock_joined_in_it_goes_and_comes_back;
mod a_tab_that_opens_where_it_was_dropped_lands_there_as_if_never_elsewhere;
mod a_tab_whose_pane_is_gone_joins_the_nearest_open_tab;
mod a_tab_with_no_open_neighbour_floats_in_a_window;
mod a_window_declared_hidden_opens_hidden_and_unfocused_until_shown;
mod a_window_narrower_than_its_chrome_is_widened_to_hold_it;
mod an_undeclared_tab_is_closed_and_the_one_shown_before_it_takes_its_place;
mod back_from_a_page_uncovers_the_one_beneath_and_a_jump_goes_back_to_where_it_was_made;
mod back_goes_to_what_opened_the_tab_and_a_switch_leaves_it;
mod back_goes_to_where_a_link_was_whatever_has_the_focus_by_then;
mod bars_of_one_tab_lie_in_the_order_they_were_dropped;
mod cancelling_a_switch_leaves_the_tab_that_was_shown;
mod closing_the_last_tab_of_a_window_closes_the_window;
mod closing_the_tab_with_the_focus_goes_on_in_its_pane;
mod dragging_a_fixed_splitter_changes_its_points;
mod dropping_a_pane_on_another_groups_all_its_tabs_with_the_tab_shown_there;
mod dropping_a_tab_on_a_pane_groups_it_with_the_tab_the_pane_shows;
mod emptying_a_pane_gives_its_room_to_the_pane_it_was_split_from;
mod focusing_a_window_puts_it_on_top_and_the_order_is_kept_with_the_layout;
mod going_back_from_a_page_leaves_what_was_open_before_or_was_taken_out_of_its_tab;
mod going_back_from_a_page_takes_what_its_links_brought_into_its_tab;
mod going_back_leaves_the_whole_document_a_tab_is_in_unless_it_stays_there;
mod in_its_pane_a_page_goes_back_to_what_opened_it_unless_that_shows_beside;
mod next_tab_walks_the_panes_split_beside_but_not_another_area;
mod next_tab_walks_the_tabs_newest_first_until_it_ends;
mod nothing_is_dropped_beside_the_panes_where_a_first_page_stands;
mod nothing_is_dropped_into_the_pane_of_pages_over_one_another;
mod opening_what_a_tab_was_opened_from_goes_back_to_it;
mod pages_and_where_back_goes_from_them_outlast_a_restart;
mod pages_over_one_another_are_one_document_named_after_the_one_shown;
mod showing_a_tab_inside_a_group_selects_the_group;
mod splitting_a_tab_with_the_next_makes_a_group_holding_a_split_view;
mod splitting_off_a_pane_keeps_its_tabs_and_its_sidebar;
mod switching_walks_the_tabs_from_the_one_shown_last;
mod tabs_passed_over_do_not_count_as_shown;
mod the_pane_holding_a_joined_dock_has_the_focus_as_the_tab_it_joined;
mod the_recent_tabs_begin_with_the_one_shown_last;
mod the_tabs_keys_and_a_tabs_own_documents_open_nothing;
mod two_documents_that_link_to_each_other_go_back_to_where_the_first_was_opened;
mod two_tabs_of_an_unlocked_group_can_be_grouped_outside_it;
mod ungrouping_puts_the_tabs_back_where_the_group_was;

fn pane_spec(key: &str) -> DockSpecPane {
    DockSpecPane {
        key: key.to_owned(),
        entries: Vec::new(),
        active: 0,
        vertical: false,
        icons_only: false,
        sidebar: SIDEBAR_WIDTH,
        keep: false,
        area: None,
        bare: false,
        hide_empty_bar: false,
        first_page_of: None,
    }
}

fn pane(key: &str, tabs: &[u64]) -> DockSpecNode {
    DockSpecNode::Pane(DockSpecPane {
        entries: tabs
            .iter()
            .map(|tab| DockSpecEntry::Tab(TabId::new(*tab)))
            .collect(),
        ..pane_spec(key)
    })
}

fn kept(key: &str, tabs: &[u64]) -> DockSpecNode {
    let mut node = pane(key, tabs);
    if let DockSpecNode::Pane(pane) = &mut node {
        pane.keep = true;
    }
    node
}

/// The files' three tabs beside a pane of `editors`, as the workspace declares them.
fn files_and_editors(editors: &[u64]) -> DockSpec {
    spec(split(
        "root",
        Direction::Horizontal,
        0.5,
        pane("files", &[1, 2, 3]),
        kept("editors", editors),
    ))
}

fn split(
    key: &str,
    direction: Direction,
    fraction: f32,
    first: DockSpecNode,
    second: DockSpecNode,
) -> DockSpecNode {
    sized(key, direction, SplitSize::Fraction(fraction), first, second)
}

fn sized(
    key: &str,
    direction: Direction,
    size: SplitSize,
    first: DockSpecNode,
    second: DockSpecNode,
) -> DockSpecNode {
    DockSpecNode::Split {
        key: key.to_owned(),
        direction,
        size,
        first: Box::new(first),
        second: Box::new(second),
    }
}

fn spec(main: DockSpecNode) -> DockSpec {
    DockSpec {
        main: Some(main),
        ..DockSpec::default()
    }
}

/// `tabs` in one pane, each of `pages` opened over another.
fn laid_over(tabs: &[u64], pages: &[(u64, u64)]) -> DockSpec {
    let pages = pages.iter();
    DockSpec {
        opens_in: pages
            .map(|(tab, over)| (TabId::new(*tab), DockOpensIn::Over(TabId::new(*over))))
            .collect(),
        ..spec(pane("editors", tabs))
    }
}

/// `tabs`, the last shown, then each of `pages` opened over another in it.
fn paged(tabs: &[u64], pages: &[(u64, u64)]) -> DockState {
    let mut state = DockState::default();
    let mut tabs = tabs.to_vec();
    state.reconcile(&laid_over(&tabs, &[]));
    state.show(TabId::new(tabs[tabs.len() - 1]));
    for (at, (page, _)) in pages.iter().enumerate() {
        tabs.push(*page);
        state.reconcile(&laid_over(&tabs, &pages[..=at]));
    }
    state
}

/// `tabs` in one pane, each of `links` opened by a link in another.
fn linked(tabs: &[u64], links: &[(u64, u64)]) -> DockSpec {
    let links = links.iter();
    DockSpec {
        opens_in: links
            .map(|(tab, from)| (TabId::new(*tab), DockOpensIn::After(TabId::new(*from))))
            .collect(),
        ..spec(pane("editors", tabs))
    }
}

fn locked(key: &str, tabs: &[u64]) -> DockSpecNode {
    let mut node = pane(key, tabs);
    if let DockSpecNode::Pane(pane) = &mut node {
        pane.area = Some(pane.key.clone());
    }
    node
}

fn sidebar_and_editors(files: &[u64], editors: &[u64]) -> DockSpec {
    spec(split(
        "workspace",
        Direction::Horizontal,
        0.25,
        locked("files", files),
        locked("editors", editors),
    ))
}

/// The first page (1) of the tab 2 beside a pane of `tabs`, each of `pages` opened over another.
fn first_page_beside(tabs: &[u64], pages: &[(u64, u64)]) -> DockSpec {
    let mut beside = locked("files", &[1]);
    if let DockSpecNode::Pane(pane) = &mut beside {
        pane.first_page_of = Some(TabId::new(2));
    }
    let mut editors = locked("editors", tabs);
    if let DockSpecNode::Pane(pane) = &mut editors {
        pane.keep = true;
    }
    DockSpec {
        main: Some(sized(
            "workspace",
            Direction::Horizontal,
            SplitSize::First(260.0),
            beside,
            editors,
        )),
        ..laid_over(&[], pages)
    }
}

fn leaf_of(state: &DockState, tab: u64) -> LeafId {
    state.find(TabId::new(tab)).expect("the tab is open").leaf
}

/// A pane with tab 1 and, beside it, the pinned group `nested` of `tabs`.
fn beside_a_pinned_group(tabs: &[u64]) -> (DockState, LeafId, GroupId) {
    let mut state = DockState::default();
    let mut main = pane_spec("main");
    main.entries = vec![
        DockSpecEntry::Tab(TabId::new(1)),
        DockSpecEntry::Group {
            key: "nested".to_owned(),
            kind: DockGroupKind::Pinned,
            root: Box::new(pane("inner", tabs)),
        },
    ];
    state.reconcile(&spec(DockSpecNode::Pane(main)));
    let leaf = leaf_of(&state, 1);
    let group = state.find_group("nested").expect("the group is open");
    (state, leaf, group)
}

/// Documents 2 and 3 in one tab among 1 and 4, last shown in the order 4, 1, 3.
fn walked() -> (DockState, LeafId) {
    let mut state = DockState::new((1..=4).map(TabId::new));
    let leaf = state.leaves(state.main())[0];
    state.group_with_next(leaf, 1);
    for tab in [2, 3, 1, 4] {
        state.show(TabId::new(tab));
    }
    (state, leaf)
}

fn tabs(state: &DockState, entries: Vec<Entry>) -> Vec<u64> {
    let documents = entries
        .into_iter()
        .flat_map(|entry| state.entry_tabs(entry));
    documents.map(TabId::value).collect()
}

/// The dock of its own of a document, whose tabs are numbered from ten times the document's number.
fn inner(document: u64) -> DockSpecNode {
    let tabs = [document * 10, document * 10 + 1];
    pane(&format!("joined:{document}/inner"), &tabs)
}

/// Documents 1 and 2, each with a dock of its own joined in its place, and `others` after them.
fn joined(others: &[u64]) -> DockSpec {
    let joined = [1, 2].map(|document| DockSpecEntry::Group {
        key: format!("joined:{document}"),
        kind: DockGroupKind::Pinned,
        root: Box::new(inner(document)),
    });
    let others = others
        .iter()
        .map(|tab| DockSpecEntry::Tab(TabId::new(*tab)));
    spec(DockSpecNode::Pane(DockSpecPane {
        entries: joined.into_iter().chain(others).collect(),
        ..pane_spec("editors")
    }))
}

/// The files (1) open 2, whose link opens 3, whose link opens 4, all in one tab.
fn followed() -> DockState {
    let mut state = DockState::default();
    state.reconcile(&linked(&[1], &[]));
    state.reconcile(&linked(&[1, 2], &[]));
    state.reconcile(&linked(&[1, 2, 3], &[(3, 2)]));
    state.reconcile(&linked(&[1, 2, 3, 4], &[(3, 2), (4, 3)]));
    state
}
/// The tabs that the next step back leaves, which stay open unless it closes them.
fn left(state: &DockState) -> Option<Vec<u64>> {
    let step = state.back()?;
    let left = state.left_going_back(step, |_| true).into_iter();
    (!state.stays_going_back(step)).then(|| left.map(|(page, _)| page.value()).collect())
}
