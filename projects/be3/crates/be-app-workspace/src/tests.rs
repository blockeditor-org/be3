use be_sdk_api::WindowsWatch;
use be_sdk_beui::be_block_content::{EditorView, EditorViewContent, ViewState, ViewStateKind};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_shell::SavedLayout;

use crate::root::FilesView;
use be_type_workspace::{FolderContent, WorkspaceContent};

use be_sdk_beui::beui::{NodeId, Rect, Vec2};

use be_sdk_beui::beui::native::Document;
use be_sdk_beui::{BlockParent, ChildContent, ChildId, HostWindowId, Picture};
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use crate::picker::PickerRoot;
use crate::rename::RenameRoot;
use crate::root::WorkspaceUiRoot;

mod a_block_in_a_tab_points_its_dialogs_at_the_tab;
mod a_block_opened_before_the_layout_is_back_is_shown_over_it;
mod a_block_opened_while_another_is_shown_gets_its_own_tab;
mod a_block_opens_in_the_editor_it_keeps_for_itself;
mod a_block_partly_of_a_newer_version_says_so_above_it;
mod a_block_tab_asks_its_editor_for_the_top_bar;
mod a_block_tab_dragged_onto_the_sidebar_stays_with_the_blocks;
mod a_block_tab_shows_what_is_unread_in_its_block;
mod a_block_tab_unlocked_from_its_grip_is_not_dropped_beside_the_files;
mod a_block_tabs_menu_mutes_its_notifications;
mod a_block_tabs_menu_previews_its_access_and_comes_back;
mod a_block_that_has_yet_to_open_has_its_menu;
mod a_closed_tab_keeps_its_views_until_its_document_is_opened_again;
mod a_closed_tab_opens_as_it_was_also_after_a_restart;
mod a_container_opens_over_the_files_or_in_a_tab_of_its_own;
mod a_copy_goes_on_once_the_picker_closes_and_answers_the_pick;
mod a_damaged_block_says_so_above_it_and_can_be_deleted;
mod a_deleted_block_says_so_above_it_and_can_be_restored;
mod a_deleted_document_leaves_the_closed_tabs;
mod a_dialog_of_a_programs_dialog_points_at_the_dialog_it_came_from;
mod a_document_an_update_loses_says_so_above_it;
mod a_document_closed_while_a_page_of_it_stays_is_the_focus_no_more;
mod a_failed_creation_is_shown_and_dismissing_it_brings_the_list_back;
mod a_file_asked_for_is_waited_for_until_something_else_is_or_the_pick_ends;
mod a_file_chosen_in_the_picker_answers_the_pick;
mod a_file_named_just_as_typed_comes_before_a_kind_so_called;
mod a_file_with_no_editor_of_its_own_opens_in_the_program_for_its_extension;
mod a_files_details_move_and_delete_it_but_never_move_a_workspace;
mod a_folder_gone_into_that_may_no_longer_be_read_stays_and_says_so;
mod a_folder_made_as_blocks_are_moved_is_named_in_its_place_and_chosen;
mod a_folder_picked_is_made_empty_in_its_place_by_no_editor;
mod a_found_file_shows_its_own_icon_and_what_is_unread_in_it;
mod a_history_open_beside_its_document_stays_going_back_once_narrow;
mod a_host_panel_the_host_asks_for_is_placed_in_its_own_window;
mod a_kind_made_of_a_file_asks_for_one_of_its_files_at_once;
mod a_kind_of_block_typed_in_the_picker_is_made_by_enter;
mod a_kind_pressed_is_created_and_answers_the_pick;
mod a_modal_window_sends_presses_on_its_parent_to_itself;
mod a_new_file_beside_a_workspace_on_a_phone_goes_to_unfiled;
mod a_page_a_block_opens_of_itself_is_a_document_of_its_own;
mod a_page_left_in_the_picker_chooses_nothing_as_it_slides_away;
mod a_page_of_a_block_opens_again_beside_the_block;
mod a_page_of_changes_to_rows_not_held_is_asked_again_whole;
mod a_page_over_another_shares_its_view_and_is_in_none_of_the_tabs_shown_last;
mod a_phone_shows_one_file_at_a_time_and_the_dock_bar_goes_back_or_switches;
mod a_pick_closed_before_its_block_is_begun_makes_none;
mod a_pick_into_unfiled_says_it_makes_the_block_there;
mod a_pick_made_with_no_place_commits_its_block_to_unfiled;
mod a_picker_whose_place_cannot_be_read_still_opens;
mod a_picker_whose_places_name_is_known_opens_as_it_loads;
mod a_presentation_offers_its_slide_templates_first;
mod a_profile_keeps_its_tabs_as_view_blocks_and_reopens_them;
mod a_programs_dialog_opens_at_its_listed_size_before_its_status_is_heard;
mod a_programs_dialog_that_resizes_itself_still_points_at_its_tab;
mod a_programs_modal_dialog_points_at_its_tab_and_dims_its_window;
mod a_reopened_phone_goes_back_through_the_files_in_the_order_they_were_shown;
mod a_reopened_tab_shows_its_saved_title_before_its_block_is_known;
mod a_reopened_workspace_with_no_file_open_shows_my_files;
mod a_revision_list_takes_names_the_host_came_by_later;
mod a_revision_saved_behind_another_tab_is_shown_once_it_is_listed;
mod a_save_adds_one_revision_row_from_what_changed;
mod a_share_refused_offline_says_why_in_the_dialog;
mod a_sheet_answers_once_however_it_is_pressed_on_its_way_out;
mod a_shown_block_is_reported_as_focused;
mod a_tab_another_device_wrote_over_is_kept_as_it_is_closed;
mod a_tab_closed_as_soon_as_it_opened_leaves_no_view;
mod a_template_copied_with_no_place_is_made_in_unfiled;
mod a_template_of_the_workspace_is_copied_into_place;
mod a_window_tab_is_locked_to_the_blocks_area_like_a_block_tab;
mod a_window_tab_never_shown_is_named_and_shown_when_its_program_raises_it;
mod a_window_tab_shows_the_icon_its_program_set;
mod a_window_the_host_makes_fullscreen_covers_the_workspace_until_it_leaves;
mod a_window_the_host_runs_gets_a_tab_until_its_program_closes_it;
mod a_window_whose_program_stopped_responding_offers_to_end_it;
mod a_window_with_a_parent_hangs_from_its_tab_and_hides_with_it;
mod a_workspace_opens_on_its_landing_page;
mod an_acceptance_the_host_refuses_says_why_in_the_share_dialog;
mod an_editor_cannot_swap_the_block_of_an_open_share_dialog;
mod an_import_goes_on_as_another_page_opens;
mod an_import_into_a_folder_is_made_inside_it;
mod an_import_with_no_place_is_made_in_unfiled;
mod an_offer_of_ownership_is_withdrawn_by_its_owner_and_accepted_by_whom_it_was_made_to;
mod an_open_menu_is_withheld_from_the_block_under_it;
mod an_unlocked_tab_split_off_among_the_editors_is_still_there_when_the_workspace_reopens;
mod an_unreadable_layout_is_kept_until_the_person_resets_it;
mod back_closes_the_rename_card;
mod back_in_the_picker_returns_to_what_was_found;
mod beside_a_wide_docks_tabs_the_picker_lists_only_what_was_closed;
mod block_type_colors_are_shown_in_the_picker;
mod blocks_are_moved_to_a_place_chosen_from_all_there_are;
mod closing_a_window_tab_asks_its_program_to_close;
mod closing_the_only_document_leaves_my_files;
mod containers_gone_into_before_the_layout_is_back_stay_over_one_another;
mod crossing_the_phone_width_keeps_the_block_on_show;
mod each_revision_picked_or_left_closes_the_preview_before_it;
mod enter_pressed_while_share_members_load_adds_the_match_once_they_arrive;
mod escape_closes_the_picker_and_answers_no_block;
mod escape_in_the_rename_card_puts_back_what_it_changed;
mod history_opens_beside_its_document_and_closes_with_it;
mod importing_a_block_file_in_the_picker_answers_the_pick;
mod new_adds_nothing_where_one_may_no_longer_add;
mod new_links_what_is_elsewhere;
mod new_of_one_kind_makes_it_with_nothing_to_choose;
mod new_offers_the_common_kinds_and_all_of_them_behind_more;
mod news_tiles_are_one_tab_stop;
mod offline_nothing_is_brought_into_a_folder_this_device_does_not_hold;
mod on_a_desktop_a_touch_opens_the_picker_as_a_sheet_and_a_mouse_as_a_card;
mod on_a_phone_a_pull_down_from_the_top_of_the_pickers_list_closes_it;
mod on_a_phone_back_after_a_swipe_goes_to_what_opened_the_page_swiped_to;
mod on_a_phone_back_goes_to_what_opened_a_page;
mod on_a_phone_back_to_the_files_puts_the_whole_tab_in_recent;
mod on_a_phone_dismissing_a_failed_creation_brings_the_list_back;
mod on_a_phone_the_list_stays_until_the_block_it_makes_is_there;
mod on_a_phone_the_picker_goes_on_from_the_sheet_it_was_asked_in;
mod on_a_phone_the_share_sheet_keeps_its_people_as_it_slides_out;
mod on_a_wide_phone_the_picker_fills_the_screens_width;
mod one_kind_picked_lists_all_of_it_the_newest_first;
mod renaming_a_tabs_block_wakes_only_that_tabs_title;
mod resetting_an_unreadable_layout_starts_afresh_and_saves_it;
mod revision_history_keeps_its_list_in_place_while_a_save_reloads_it;
mod revision_history_on_a_phone_and_late_replies;
mod revision_history_previews_a_file_on_a_phone;
mod revision_history_previews_and_restores_and_moves_to_another_file;
mod search_goes_to_what_was_shown_lately;
mod search_opens_before_where_it_makes_is_known;
mod sharing_a_block_grants_the_people_added_and_lists_them_again;
mod showing_a_block_with_another_editor_switches_its_tab;
mod switching_from_a_block_to_a_host_panel_keeps_the_panel_on_show;
mod the_back_gesture_on_a_phone_leaves_a_file_for_the_files;
mod the_blocks_area_splits_into_two_with_block_tabs_in_each;
mod the_editors_pane_says_no_file_is_open_once_its_tabs_are_in_another;
mod the_files_stand_beside_the_tabs_or_behind_a_button_or_beneath_my_files_by_the_width;
mod the_history_asked_for_in_a_page_opens_beside_it;
mod the_owner_offers_a_block_from_the_share_dialog_once_confirmed;
mod the_picker_follows_only_the_blocks_it_shows;
mod the_pickers_rows_show_what_is_unread_in_each_block;
mod the_places_blocks_may_be_moved_to_are_a_tree;
mod the_rename_card_sets_a_blocks_name_icon_and_color;
mod the_rename_form_opens_with_its_name_selected;
mod the_rename_form_saves_a_typed_name_and_closes_on_enter;
mod the_share_dialog_grants_no_knows_it_exists_but_shows_one_held;
mod the_share_dialog_lists_again_when_a_contact_is_made;
mod the_share_dialog_makes_a_join_link_on_a_hosted_block;
mod the_share_dialog_makes_copies_and_revokes_share_links;
mod the_share_dialog_says_where_each_persons_access_comes_from;
mod the_ways_a_type_begins_stand_under_its_name_and_its_tile_makes_the_common_one;
mod two_files_show_together_on_a_phone;
mod what_a_folder_in_a_tab_of_its_own_opens_gets_a_tab_too;
mod what_is_added_to_a_tab_opens_beside_its_document;
mod what_is_picked_by_its_name_to_add_to_a_folders_tab_gets_a_tab_too;
mod what_is_shown_of_a_block_an_update_loses_says_so_where_it_can_be_read;
mod what_is_typed_in_the_picker_finds_files_and_names_new_ones;
mod what_new_makes_goes_where_it_was_asked_for;
mod widening_the_phone_with_its_switcher_open_keeps_the_workspace;

const SHOWN_TYPE: Uuid = Uuid::from_u128(0x7368_6f77_6e2d_7479_7065_2d74_6573_7431);
const TEMPLATE_EDITOR: Uuid = Uuid::from_u128(0x7465_6d70_6c61_7465_2d65_6469_746f_7231);
const TEMPLATE_TYPE: Uuid = Uuid::from_u128(0x7465_6d70_6c61_7465_2d74_7970_6531_0000);

struct Fixture<A: be_sdk_beui::BeuiRoot + be_sdk_beui::AppEditor = WorkspaceUiRoot> {
    test: BeuiTest<A>,
    host: Host,
    windows: Vec<TestWindow>,
    reported: HashMap<ChildId, TestWindow>,
    opened: HashSet<ChildId>,
    /// Whether the blocks it places open.
    opens: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct TestWindow {
    id: u64,
    title: String,
    name: String,
    program_id: String,
    parent: Option<u64>,
    modal: bool,
    size: Vec2,
    fullscreen: bool,
    icon: Option<Picture>,
    raised: u64,
    unresponsive: bool,
    foreign: bool,
}

impl TestWindow {
    fn named(&self, parent: Option<&TestWindow>) -> String {
        let name = match self.name.is_empty() {
            true => parent.map_or_else(String::new, |parent| parent.name.clone()),
            false => self.name.clone(),
        };
        let title = self.title.trim();
        let title = title
            .strip_suffix(&format!(" - {name}"))
            .filter(|_| !name.is_empty())
            .unwrap_or(title);
        let untitled = title.is_empty() || title == name || title == self.program_id;
        match (name.is_empty(), untitled) {
            (true, _) => title.to_owned(),
            (false, true) => name,
            (false, false) => format!("{name} \u{2014} {title}"),
        }
    }

    fn listed(&self) -> be_sdk_beui::HostWindow {
        be_sdk_beui::HostWindow {
            id: HostWindowId(self.id),
            kind: be_sdk_beui::WindowKind::Window,
            parent: self.parent.map(HostWindowId),
            modal: self.modal,
            program_id: self.program_id.clone(),
            origin: be_sdk_beui::WindowOrigin {
                foreign: self.foreign,
                ..Default::default()
            },
            size: (self.size.x >= 1.0 && self.size.y >= 1.0).then_some(self.size),
            maximized: false,
        }
    }
}

impl<A: be_sdk_beui::BeuiRoot + be_sdk_beui::AppEditor> Fixture<A> {
    fn new(test: BeuiTest<A>, host: Host) -> Self {
        Self {
            test,
            host,
            windows: Vec::new(),
            reported: HashMap::new(),
            opened: HashSet::new(),
            opens: true,
        }
    }

    fn settle(&mut self) {
        self.test.run();
        for _ in 0..4 {
            if !self.report_windows() && !(self.opens && self.open_blocks()) {
                break;
            }
            self.test.run();
        }
    }

    fn show_windows(&mut self, windows: &[TestWindow]) {
        self.windows = windows.to_vec();
        let listed: Vec<be_sdk_beui::HostWindow> = windows.iter().map(TestWindow::listed).collect();
        self.host.set_watched::<WindowsWatch>(&listed);
        self.settle();
    }

    /// Reports each block newly placed as opened, as the host does.
    fn open_blocks(&mut self) -> bool {
        let placed: HashSet<ChildId> = self
            .test
            .every_child()
            .iter()
            .filter(|placement| matches!(placement.content, ChildContent::Block { .. }))
            .map(|placement| placement.child)
            .collect();
        let opened = std::mem::replace(&mut self.opened, placed.clone());
        let mut new = false;
        for child in placed.difference(&opened) {
            self.test.report_child(*child, |_| {});
            new = true;
        }
        new
    }

    fn report_windows(&mut self) -> bool {
        let placed: Vec<(ChildId, u64)> = self
            .test
            .every_child()
            .iter()
            .filter_map(|placement| match placement.content {
                ChildContent::Window(window) => Some((placement.child, window.0)),
                _ => None,
            })
            .collect();
        let mut reported = false;
        for (child, id) in placed {
            let Some(window) = self.windows.iter().find(|held| held.id == id).cloned() else {
                continue;
            };
            if self.reported.get(&child) == Some(&window) {
                continue;
            }
            self.reported.insert(child, window.clone());
            let parent = window
                .parent
                .and_then(|parent| self.windows.iter().find(|held| held.id == parent));
            let title = window.named(parent);
            self.test.report_child(child, move |status| {
                status.title = Some(title);
                status.icon = window.icon;
                status.group = Some(window.program_id).filter(|id| !id.is_empty());
                status.raised = window.raised;
                status.unresponsive = window.unresponsive;
                status.state.presents = window.fullscreen;
                status.state.intrinsic = Some(be_sdk_beui::Vec2 {
                    x: window.size.x,
                    y: window.size.y,
                });
            });
            reported = true;
        }
        reported
    }

    fn focused_windows(&mut self) -> Vec<u64> {
        let given = self.test.take_keyboard_asks();
        given
            .into_iter()
            .filter_map(|child| self.reported.get(&child).map(|window| window.id))
            .collect()
    }

    fn closed_windows(&mut self) -> Vec<u64> {
        let closes = self.test.take_child_closes();
        closes
            .into_iter()
            .filter_map(|child| self.reported.get(&child).map(|window| window.id))
            .collect()
    }

    fn shown(&self) -> Vec<Uuid> {
        self.test
            .children()
            .iter()
            .filter_map(|placement| placement.content.block_id())
            .collect()
    }

    fn focused(&self) -> Option<Uuid> {
        self.test.editor().focused().current().block_id
    }

    fn says(&self, words: &str) -> bool {
        let document = self.test.document();
        document
            .root()
            .is_some_and(|root| find_text(&document, root, words, Match::Contains).is_some())
    }

    fn click_text(&mut self, words: &str) {
        let center = self.text_rect(words).center();
        self.test.click(center);
        self.settle();
    }

    fn text_rect(&self, words: &str) -> Rect {
        let document = self.test.document();
        let node = document
            .root()
            .and_then(|root| find_text(&document, root, words, Match::Contains))
            .unwrap_or_else(|| panic!("{words:?} is on screen"));
        document.node_rect(node).expect("the text is laid out")
    }

    fn drag_text(&mut self, words: &str, to: be_sdk_beui::beui::Pos2) {
        let from = self.text_rect(words).center();
        self.test.drag(from, to);
        self.settle();
        self.test.settle();
    }

    /// Opens the history of the document shown from its More.
    fn show_history(&mut self) {
        self.test.click("dock.editors.menu");
        self.settle();
        self.test.click("dock.editors.menu.workspace.history");
        self.settle();
        self.test.settle();
    }

    fn open_tabs(&self) -> usize {
        self.tab_closes().len()
    }

    fn close_active_tab(&mut self) {
        let cross = self
            .tab_closes()
            .first()
            .copied()
            .expect("an open tab can be closed");
        self.test.click(cross.center());
        self.settle();
    }

    fn tab_closes(&self) -> Vec<Rect> {
        let document = self.test.document();
        let mut closes: Vec<String> = self
            .test
            .test_ids()
            .iter()
            .map(|(id, _)| id)
            .filter(|id| id.starts_with("dock.tab.") && id.ends_with(".close"))
            .map(str::to_owned)
            .collect();
        closes.sort_by(|a, b| (a.len(), a).cmp(&(b.len(), b)));
        closes
            .iter()
            .filter_map(|id| document.find_test_id(id))
            .filter_map(|close| document.node_rect(close))
            .collect()
    }
}

const PROGRAMS: [(&str, &str); 5] = [
    ("org.gnome.TextEditor", "Text Editor"),
    ("org.gnome.Terminal", "Terminal"),
    ("com.github.PintaProject.Pinta", "Pinta"),
    ("org.mozilla.firefox", "Firefox"),
    ("org.gnome.Totem", "Videos"),
];

fn window(id: u64, title: &str, parent: Option<u64>) -> TestWindow {
    let (program_id, name) = match parent {
        Some(_) => ("", ""),
        None => PROGRAMS
            .into_iter()
            .find(|(_, name)| title == *name || title.ends_with(&format!(" - {name}")))
            .unwrap_or(("", "")),
    };
    TestWindow {
        id,
        title: title.to_owned(),
        name: name.to_owned(),
        program_id: program_id.to_owned(),
        parent,
        modal: false,
        size: Vec2::new(320.0, 200.0),
        fullscreen: false,
        icon: None,
        raised: 0,
        unresponsive: false,
        foreign: false,
    }
}

fn placed_windows(fixture: &Fixture) -> Vec<(u64, Rect)> {
    fixture
        .test
        .children()
        .iter()
        .filter_map(|placement| match placement.content {
            ChildContent::Window(window) => Some((window.0, placement.rect)),
            _ => None,
        })
        .collect()
}

fn editor() -> (Fixture, Uuid) {
    editor_sized(None)
}

fn editor_sized(size: Option<Vec2>) -> (Fixture, Uuid) {
    open_editor(size, None)
}

const SESSION: Uuid = Uuid::from_u128(0x3a_0001);

fn profiled(layout: Option<ViewState>) -> (Fixture, Uuid) {
    profiled_sized(None, layout)
}

fn profiled_sized(size: Option<Vec2>, layout: Option<ViewState>) -> (Fixture, Uuid) {
    let mut profile = EditorView::document(None);
    if let Some(layout) = layout {
        let edit = profile
            .root()
            .put_stored(SavedLayout::ID, Some(&layout), 1, Uuid::nil());
        profile.apply(&edit);
    }
    open_editor(size, Some(profile))
}

fn open_editor(size: Option<Vec2>, profile: Option<EditorViewContent>) -> (Fixture, Uuid) {
    let workspace = SESSION;
    let opened = Uuid::from_u128(0x3a_0002);
    let host = Host::default();
    host.set_editable(true);
    host.set_client_id(Uuid::from_u128(0x3a_0003));
    if profile.is_some() {
        host.set_view_block(Some(workspace));
    }
    let editor = open(&host, workspace);
    let test = match size {
        Some(size) => BeuiTest::new(editor).with_size(size),
        None => BeuiTest::new(editor),
    };
    let mut fixture = Fixture::new(test, host);
    if let Some(profile) = profile {
        fixture.test.hold(None, profile);
    }
    fixture.settle();
    (fixture, opened)
}

fn unreadable_layout() -> ViewState {
    ViewState {
        bytes: vec![0xff; 6],
    }
}

fn profile(fixture: &mut Fixture) -> EditorView {
    fixture.test.kept_view(None).root()
}

fn show(fixture: &mut Fixture, id: Uuid, via: Option<Uuid>) {
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::OpenRequest {
            via,
            ..be_sdk_beui::OpenRequest::of(id, SHOWN_TYPE)
        }),
    ));
    fixture.settle();
}

/// The child the workspace shows `block` in, the topmost of its pages.
fn child_of(fixture: &Fixture, block: Uuid) -> be_sdk_beui::ChildId {
    let children = fixture.test.children();
    let mut shown = children.iter().rev().filter(|placed| {
        matches!(placed.content, ChildContent::Block { block_id, .. } if block_id == block)
    });
    shown.next().expect("the block is shown").child
}

/// Opens the page of `block` in `editor` that `child` asks for.
fn show_page(
    fixture: &mut Fixture,
    block: Uuid,
    editor: Uuid,
    place: be_sdk_beui::PagePlace,
    child: Option<be_sdk_beui::ChildId>,
) {
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::OpenRequest {
            from: child,
            editor: Some(editor),
            page: Some(place),
            ..be_sdk_beui::OpenRequest::of(block, SHOWN_TYPE)
        }),
    ));
    fixture.settle();
    fixture.test.settle();
}

/// Opens `to` as a link in `from` does.
fn follow(fixture: &mut Fixture, from: Uuid, to: Uuid) {
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::OpenRequest {
            from: Some(child_of(fixture, from)),
            ..be_sdk_beui::OpenRequest::of(to, SHOWN_TYPE)
        }),
    ));
    fixture.settle();
    fixture.test.settle();
}

fn close_tab(fixture: &mut Fixture, tab: &str) {
    fixture.test.click(format!("dock.tab.{tab}.close"));
    fixture.settle();
    fixture.test.settle();
}

fn kept_recent(fixture: &mut Fixture) -> be_sdk_beui::Recent {
    let kept = profile(fixture).view_state::<be_sdk_beui::Recent>(None);
    kept.expect("the tabs shown last are kept").expect("read")
}

/// The blocks of each tab shown last.
fn recent(fixture: &mut Fixture) -> Vec<Vec<Uuid>> {
    let kept = kept_recent(fixture);
    let tabs = kept.open.into_iter().chain(kept.closed);
    tabs.map(|tab| tab.documents.iter().map(|held| held.block).collect())
        .collect()
}

fn view_of(fixture: &mut Fixture, block: Uuid) -> Uuid {
    let kept = kept_recent(fixture);
    let tabs = kept.open.into_iter().chain(kept.closed);
    let mut documents = tabs.flat_map(|tab| tab.documents);
    let held = documents.find(|held| held.block == block);
    held.and_then(|held| held.view.block())
        .expect("its view is kept")
}

fn filter() -> be_sdk_beui::BlockFilter {
    be_sdk_beui::BlockFilter::default()
}

fn making_in(place: BlockParent) -> be_sdk_beui::BlockFilter {
    be_sdk_beui::BlockFilter {
        purpose: be_sdk_beui::PickPurpose::New(place),
        ..filter()
    }
}

fn going_from(place: BlockParent, recent: Vec<Uuid>) -> be_sdk_beui::BlockFilter {
    be_sdk_beui::BlockFilter {
        purpose: be_sdk_beui::PickPurpose::GoTo { place, recent },
        ..filter()
    }
}

/// The search the picker asks as `text` is typed in it.
fn typing(text: &str) -> be_sdk_beui::Search {
    be_sdk_beui::Search {
        text: text.to_owned(),
        most: 50,
        ..be_sdk_beui::Search::default()
    }
}

/// Goes to the page of all the kinds.
fn more_kinds(fixture: &mut Fixture<PickerRoot>) {
    // As it comes to rest.
    fixture.test.settle();
    fixture.test.click("picker.every");
    fixture.settle();
    fixture.test.settle();
}

/// A chat named `name` in `parent` with `messages` from someone else that this account has
/// not read, so its `BlockInfo::unread` counts them, as be-host counts a chat's.
fn unread_chat(fixture: &mut Fixture, parent: BlockParent, name: &str, messages: i64) -> Uuid {
    use be_sdk_beui::be_block_content::BlockContent;
    use be_type_chat::{ChatContent, ChatEntry, ChatReadsContent};
    let store = fixture.test.store();
    store.register(be_type_chat::registrations());
    let chat = Uuid::new_v4();
    let mut info = be_sdk_beui::BlockInfo::new(chat, ChatContent::CONTENT_TYPE, parent);
    info.set_name(name);
    store.add_block(info);
    fixture.test.hold(Some(chat), ChatContent::default());
    let rosa = Uuid::from_u128(0x7e1a_0000_0000_4000_8000_0000_0000_0002);
    for at in 1..=messages {
        let message = ChatEntry::Message {
            time: at,
            body: format!("Message {at}"),
            reply_to: None,
            attachments: Vec::new(),
        };
        fixture
            .test
            .store()
            .log_entry(Some(chat), rosa, message.encode(), Some(at));
    }
    // Where this account read its chats up to: nothing yet.
    fixture
        .test
        .hold(Some(Uuid::new_v4()), ChatReadsContent::default());
    chat
}

/// Keeps a block of My files, "Weekly plan", as a template, and answers which it is.
fn keep_a_template(fixture: &mut Fixture) -> Uuid {
    use be_sdk_beui::be_block::{Home, HomeContent, Settings, SettingsContent, WORKSPACE_TYPE};
    use be_sdk_beui::be_block_content::be_block_model::BlockRef;
    use be_sdk_beui::be_block_content::{BlockContent, SETTINGS};
    use be_sdk_beui::{BlockInfo, BlockParent};

    fixture.test.catalog(catalog());
    let my_files =
        be_sdk_beui::be_block::my_files(fixture.host.organization_id(), fixture.host.account_id());
    let [settings, home, template] = [2, 3, 4].map(|id| Uuid::from_u128(0x7e_1000 + id));
    let store = fixture.test.store();
    let mut files = BlockInfo::new(my_files, WORKSPACE_TYPE, BlockParent::Root);
    files.metadata.insert(&SETTINGS, &BlockRef(settings));
    files.references = vec![settings, template];
    store.add_block(files);
    store.add_block(BlockInfo::new(
        settings,
        SettingsContent::CONTENT_TYPE,
        BlockParent::Block(my_files),
    ));
    store.add_block(BlockInfo::new(
        home,
        HomeContent::CONTENT_TYPE,
        BlockParent::Block(settings),
    ));
    let mut weekly = BlockInfo::new(template, SHOWN_TYPE, BlockParent::Block(my_files));
    weekly.set_name("Weekly plan");
    store.add_block(weekly);
    let mut kinds = SettingsContent::default();
    kinds.apply(&Settings::set_kind(HomeContent::CONTENT_TYPE, home));
    fixture.test.hold(Some(settings), kinds);
    let mut kept = HomeContent::default();
    kept.apply(&Home::keep_template(template, true));
    fixture.test.hold(Some(home), kept);
    fixture.settle();
    template
}

fn picking(
    beside: &Fixture,
    filter: be_sdk_beui::BlockFilter,
    parent: be_sdk_beui::BlockParent,
) -> Fixture<PickerRoot> {
    picking_with(beside, filter, parent, None)
}

fn picking_with(
    beside: &Fixture,
    filter: be_sdk_beui::BlockFilter,
    parent: be_sdk_beui::BlockParent,
    sheet: Option<u32>,
) -> Fixture<PickerRoot> {
    let host = Host::default();
    host.set_editable(true);
    host.set_client_id(Uuid::from_u128(0x3a_0003));
    host.set_account_id(beside.host.account_id());
    host.set_organization_id(beside.host.organization_id());
    let request = be_sdk_beui::OpenPicker {
        filter,
        parent,
        sheet,
    };
    let test =
        BeuiTest::picker_beside(&beside.test, host.clone(), request).with_size(beside.test.size());
    let mut fixture = Fixture::new(test, host);
    fixture.settle();
    fixture
}

/// A pick of where `block` is moved to, among the folders there are.
fn moving(beside: &Fixture, block: Uuid, sheet: Option<u32>) -> Fixture<PickerRoot> {
    use be_sdk_beui::be_block_content::BlockContent;
    use be_sdk_beui::{MovedBlock, NamedBlock, Search, SearchResults};
    let containers = [WorkspaceContent::CONTENT_TYPE, FolderContent::CONTENT_TYPE];
    let store = beside.test.store();
    let from = store.block(block).and_then(|block| block.parent).unwrap();
    let named = PLACES.all().into_iter().filter_map(|id| {
        let info = store.block(id)?;
        containers.contains(&info.block_type).then(|| NamedBlock {
            block_id: id,
            block_type: info.block_type,
            name: info.name().unwrap_or_default(),
            parent: info.parent,
            folders: Vec::new(),
            can_edit: true,
        })
    });
    let found = SearchResults {
        names: named.collect(),
        searched: true,
        ..SearchResults::default()
    };
    let moved = MovedBlock {
        block_id: block,
        from,
        linked: false,
    };
    let filter = be_sdk_beui::BlockFilter {
        purpose: be_sdk_beui::PickPurpose::Move(vec![moved]),
        ..filter()
    };
    let mut fixture = picking_with(beside, filter, BlockParent::Root, sheet);
    let mut types = containers.to_vec();
    types.sort_unstable();
    let search = Search {
        types,
        except: vec![block],
        most: 2_000,
        ..Search::default()
    };
    let roots = vec![store.block(PLACES.space).unwrap()];
    fixture
        .host
        .set_blocks(be_sdk_beui::BlockQuery::Roots, roots);
    fixture.host.set_search(search, found);
    fixture.settle();
    fixture
}

fn renaming(beside: &Fixture, block: Uuid, sheet: Option<u32>) -> Fixture<RenameRoot> {
    let host = Host::default();
    host.set_editable(true);
    host.set_client_id(Uuid::from_u128(0x3a_0004));
    host.set_account_id(beside.host.account_id());
    host.set_organization_id(beside.host.organization_id());
    let test = BeuiTest::rename_beside(&beside.test, host.clone(), block, sheet)
        .with_size(Vec2::new(392.0, 560.0));
    let mut fixture = Fixture::new(test, host);
    fixture.settle();
    fixture
}

fn catalog() -> be_sdk_beui::Catalog {
    use be_sdk_beui::be_block_content::BlockContent;
    let kind = |block_type: Uuid, name: &str, icon: &str| {
        let holds =
            [FolderContent::CONTENT_TYPE, WorkspaceContent::CONTENT_TYPE].contains(&block_type);
        be_sdk_beui::BlockTypeDescriptor {
            block_type,
            display_name: name.to_owned(),
            color: None,
            icon_codepoint: icon.to_owned(),
            children: be_sdk_api::ChildOperations {
                add: holds,
                delete: holds,
                replace: holds,
                reorder: holds,
            },
            press: match holds {
                true => be_sdk_api::Press::Zoom,
                false => be_sdk_api::Press::Open,
            },
            plain_file: false,
            early: false,
        }
    };
    be_sdk_beui::Catalog {
        types: vec![
            kind(FolderContent::CONTENT_TYPE, "Folder", "\u{e0d7}"),
            kind(WorkspaceContent::CONTENT_TYPE, "Workspace", "\u{e2d0}"),
            kind(SHOWN_TYPE, "Text", "\u{e0cc}"),
            kind(TEMPLATE_TYPE, "Note", "\u{e185}"),
        ],
        templates: vec![be_sdk_beui::TemplateDescriptor {
            editor: TEMPLATE_EDITOR,
            template: "main".to_owned(),
            block_type: TEMPLATE_TYPE,
            name: "Note".to_owned(),
            icon_codepoint: "\u{e185}".to_owned(),
            category: be_sdk_beui::TemplateCategory::Regular,
            common: Some(1),
            file: None,
        }],
        editors: Vec::new(),
    }
}

const WIDE: Vec2 = Vec2::new(1100.0, 600.0);
const SIDEBAR_EDGE: f32 = crate::root::FILES_WIDTH;
const SIDEBAR: be_sdk_beui::beui::Pos2 =
    be_sdk_beui::beui::Pos2::new(SIDEBAR_EDGE / 2.0, WIDE.y / 2.0);

fn two_blocks() -> (Fixture, Places) {
    let (fixture, _) = editor_sized(Some(WIDE));
    with_two_blocks(fixture)
}

fn with_two_blocks(mut fixture: Fixture) -> (Fixture, Places) {
    let places = places(&mut fixture);
    show(&mut fixture, places.minutes, None);
    show(&mut fixture, places.budget, Some(places.minutes));
    (fixture, places)
}

const BELOW_SIDEBAR: be_sdk_beui::beui::Pos2 =
    be_sdk_beui::beui::Pos2::new(SIDEBAR_EDGE / 2.0, WIDE.y - 40.0);

fn open_grip_menu(fixture: &mut Fixture, pane: &str) {
    let at = {
        let document = fixture.test.document();
        document
            .find_test_id(&format!("dock.grip.{pane}"))
            .and_then(|grip| document.node_rect(grip))
            .unwrap_or_else(|| panic!("the {pane} pane has a grip"))
            .center()
    };
    fixture
        .test
        .click_with(at, be_sdk_beui::beui::PointerButton::Secondary);
    fixture.settle();
}

fn placed_in_sidebar(fixture: &Fixture, block: Uuid) -> Option<bool> {
    fixture
        .test
        .children()
        .iter()
        .find(|placement| placement.content.block_id() == Some(block))
        .map(|placement| placement.rect.right() <= SIDEBAR_EDGE + 1.0)
}

const PLACES: Places = Places {
    space: Uuid::from_u128(0x3a_0101),
    trips: Uuid::from_u128(0x3a_0102),
    work: Uuid::from_u128(0x3a_0103),
    q4: Uuid::from_u128(0x3a_0104),
    minutes: Uuid::from_u128(0x3a_0105),
    budget: Uuid::from_u128(0x3a_0106),
};

struct Places {
    space: Uuid,
    trips: Uuid,
    work: Uuid,
    q4: Uuid,
    minutes: Uuid,
    budget: Uuid,
}

impl Places {
    fn all(&self) -> [Uuid; 6] {
        let Self {
            space,
            trips,
            work,
            q4,
            minutes,
            budget,
        } = *self;
        [space, trips, work, q4, minutes, budget]
    }
}

fn places<A: be_sdk_beui::BeuiRoot + be_sdk_beui::AppEditor>(fixture: &mut Fixture<A>) -> Places {
    use be_sdk_beui::BlockInfo;
    use be_sdk_beui::be_block_content::BlockContent;
    let places = PLACES;
    let block = |id: Uuid, block_type: Uuid, parent: BlockParent, name: &str, children: &[Uuid]| {
        let mut info = BlockInfo::new(id, block_type, parent);
        info.set_name(name);
        info.references = children.to_vec();
        info
    };
    let folder = FolderContent::CONTENT_TYPE;
    let store = fixture.test.store();
    store.add_block(block(
        places.space,
        WorkspaceContent::CONTENT_TYPE,
        BlockParent::Root,
        "Team space",
        &[places.trips, places.work],
    ));
    store.add_block(block(
        places.trips,
        folder,
        BlockParent::Block(places.space),
        "Trips",
        &[],
    ));
    store.add_block(block(
        places.work,
        folder,
        BlockParent::Block(places.space),
        "Work",
        &[places.q4, places.minutes, places.budget],
    ));
    store.add_block(block(
        places.q4,
        folder,
        BlockParent::Block(places.work),
        "Q4",
        &[],
    ));
    store.add_block(block(
        places.minutes,
        SHOWN_TYPE,
        BlockParent::Block(places.work),
        "Minutes",
        &[],
    ));
    store.add_block(block(
        places.budget,
        SHOWN_TYPE,
        BlockParent::Block(places.work),
        "Budget",
        &[],
    ));
    fixture.settle();
    places
}

fn report_creation<A: be_sdk_beui::BeuiRoot + be_sdk_beui::AppEditor>(
    fixture: &mut Fixture<A>,
    progress: be_sdk_beui::CreationProgress,
) {
    fixture.test.report_children(|placement, status| {
        if matches!(
            placement.content,
            be_sdk_beui::ChildContent::Creation { .. }
        ) {
            status.creation = Some(progress.clone());
        }
    });
    fixture.settle();
}

/// `revisions` as a whole page of a block's revisions (`list-revisions`).
fn whole(revisions: Vec<be_sdk_beui::Revision>) -> be_sdk_beui::RevisionsPage {
    be_sdk_beui::RevisionsPage {
        sequence: 1,
        whole: true,
        revisions,
        removed: Vec::new(),
    }
}

/// A catalog whose templates' type an update loses, among types it doesn't.
fn early_catalog() -> be_sdk_beui::Catalog {
    let mut types = catalog();
    types
        .types
        .iter_mut()
        .find(|entry| entry.block_type == TEMPLATE_TYPE)
        .expect("the catalog lists it")
        .early = true;
    types
}
