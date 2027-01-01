use be_sdk_beui::be_block_content::EditorViewContent;
use be_sdk_beui::beui::native::Document;
use be_sdk_beui::beui::{Input, Modifiers, NodeId, PointerButton, Pos2, Vec2};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_workspace::{FolderContent, WorkspaceContent};
use uuid::Uuid;

use crate::root::FileTreeRoot;
use crate::root::rows::section_query;
use be_sdk_beui::PagePlace;
use be_sdk_beui::Preferences;
use be_sdk_beui::Stepped;
use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::be_block::FilesSection;
use be_sdk_beui::be_block_content::{BlockContent, THUMBHASH, Thumbhash};
use be_sdk_beui::beui::Key;
use be_sdk_beui::beui::clipboard::{Blocks, ClipBlock, ClipFormat as _, ListedIn, formats};
use be_sdk_beui::beui::styled::{LOADING_GRACE, ThemeKind};
use be_sdk_beui::{AccessLevel, BlockCommand, BlockInfo, BlockParent, BlockQuery, DropAction};
use be_sdk_test::HostCall;

mod a_block_carried_in_from_elsewhere_drops_among_the_rows_in_that_place;
mod a_block_carried_in_from_elsewhere_drops_into_a_folder_row;
mod a_block_offered_to_own_is_listed_above_what_is_shared_and_opens_its_share_dialog;
mod a_block_only_an_open_tab_shows_is_not_used_anywhere;
mod a_block_s_arrangement_is_kept_in_the_view;
mod a_block_s_children_show_as_small_or_large_icons;
mod a_block_selected_in_two_places_is_copied_and_moved_once;
mod a_block_the_picker_put_in_another_folder_stays_there;
mod a_block_whose_key_has_not_arrived_shows_locked_and_a_shared_workspace_can_be_left;
mod a_chat_row_counts_its_unread_messages_until_they_are_read;
mod a_copy_made_once_its_folders_row_is_gone_is_still_put_in_the_folder;
mod a_folder_carried_in_is_not_taken_by_the_page_of_one_inside_it;
mod a_folder_opens_as_a_page_and_a_file_as_a_document;
mod a_folder_reopened_from_the_view_is_listed_before_the_files_are_shown;
mod a_folder_selected_with_what_is_in_it_goes_once;
mod a_folder_shown_as_icons_takes_a_paste_on_its_tiles;
mod a_folder_sorted_by_size_reorders_as_a_child_grows;
mod a_folder_still_loading_says_so_only_after_a_moment;
mod a_folder_that_could_not_be_listed_says_why;
mod a_folders_page_shows_what_it_holds_by_its_picture_or_its_icon;
mod a_folders_page_tells_the_folders_above_it_and_opens_each;
mod a_link_carried_in_from_another_page_moves_out_of_the_folder_that_links_to_it;
mod a_link_to_a_deleted_block_is_marked_and_can_restore_it;
mod a_linked_block_it_cannot_see_shows_no_access_rather_than_locked;
mod a_listing_reads_again_only_the_block_that_changed;
mod a_name_longer_than_a_name_holds_is_refused_and_said_why;
mod a_narrow_files_pane_on_a_desktop_keeps_the_tree;
mod a_new_block_s_rename_is_dropped_once_a_press_in_the_files_brings_the_keyboard_back;
mod a_new_block_s_rename_is_dropped_once_the_files_are_hidden;
mod a_new_block_s_rename_is_dropped_once_the_keyboard_goes_to_another_block;
mod a_new_block_undone_is_deleted_and_made_again;
mod a_new_block_whose_row_shows_before_the_picker_gives_the_keyboard_back_is_named;
mod a_new_workspace_is_made_at_the_top_and_named_in_place;
mod a_page_shown_sorted_takes_what_is_carried_in_as_one_place;
mod a_page_that_shows_nothing_says_why;
mod a_pages_menu_does_to_its_block_what_its_rows_does;
mod a_phone_lists_what_is_shared_with_it;
mod a_phone_reaches_the_account_s_system_blocks;
mod a_phrase_hit_marks_and_opens_at_its_words_in_a_row;
mod a_pinned_block_is_listed_first_in_its_workspace;
mod a_press_before_the_view_is_read_replaces_nothing_it_kept;
mod a_rename_ends_as_left_once_the_keyboard_goes_to_another_block;
mod a_row_carried_among_its_siblings_parts_them_and_is_reordered_on_drop;
mod a_row_dragged_out_is_a_block_elsewhere_and_is_taken_back_once_its_row_is_gone;
mod a_row_dragged_out_says_which_tab_it_is;
mod a_row_dropped_between_the_rows_of_another_folder_moves_there_in_that_place;
mod a_row_dropped_into_an_open_folder_as_its_gap_closes_takes_what_is_left_of_it;
mod a_row_in_a_folder_is_reordered_among_its_siblings;
mod a_row_says_at_most_two_things_of_its_block;
mod a_row_whose_access_or_settings_are_its_own_opens_them_from_an_icon;
mod a_row_whose_container_keeps_no_order_only_moves_into_folders;
mod a_section_of_the_files_opens_as_a_page_of_its_own;
mod a_tab_closed_or_opened_moves_no_file_from_under_the_pointer;
mod a_tag_from_the_workspace_marks_a_block_and_shows_on_its_row;
mod a_text_block_s_children_list_and_sort_like_a_folder_s;
mod a_tree_is_compact_or_comfortable_as_picked_whatever_points_at_it;
mod a_tree_whose_view_block_cannot_be_read_still_shows;
mod a_tree_whose_view_block_never_loads_still_shows;
mod a_troubled_row_says_why_on_rows_and_cards;
mod a_workspace_header_adds_into_that_workspace;
mod a_workspace_is_shown_with_what_it_holds_already_listed;
mod a_workspace_opened_or_closed_is_kept_as_it_is;
mod a_workspace_s_rows_follow_the_order_it_lists_its_children_in;
mod an_empty_folder_offers_the_kinds_of_new_where_one_may_add;
mod an_imported_file_opens_without_renaming_its_row;
mod an_opened_folder_is_kept_open_in_the_view_and_reopens_open;
mod an_undo_refused_for_good_is_let_go_of;
mod arrows_from_the_filter_open_what_it_finds_in_content;
mod cancelling_the_add_picker_adds_nothing;
mod clicking_the_chevron_opens_and_closes_its_own_row;
mod copy_and_cut_put_a_block_reference_on_the_clipboard;
mod dropping_a_row_on_the_middle_of_a_folder_still_moves_it_inside;
mod enter_in_the_filter_opens_the_file_it_names_over_what_it_finds_in_content;
mod enter_right_after_choosing_a_new_block_confirms_its_name;
mod every_row_opens_its_page_even_one_with_nothing_inside;
mod expanding_a_folder_shows_its_children_without_more_input;
mod export_as_offers_what_a_closed_editor_exports;
mod exporting_a_block_as_its_own_file_reads_it_from_the_host_and_saves_it;
mod exporting_any_block_as_a_block_file_asks_the_host_for_it;
mod icon_and_color_asks_the_host_from_the_row_and_the_row_shows_what_is_chosen;
mod in_a_folders_page_new_adds_straight_into_it;
mod inspecting_a_row_shows_what_is_known_about_its_block;
mod inspecting_a_workspace_says_which_account_it_came_from;
mod leave_is_offered_on_a_phone_but_never_to_an_administrator;
mod my_files_offers_no_delete_but_another_workspace_does;
mod nothing_is_put_in_the_page_of_what_is_shared_or_deleted;
mod open_with_offers_the_programs_that_open_a_files_extension;
mod open_with_opens_a_block_in_the_editor_chosen_for_it;
mod opens_in_keeps_an_editor_for_one_block;
mod paste_on_a_folder_moves_a_cut_link_out_of_where_it_was;
mod paste_on_a_folder_places_the_copied_blocks_there;
mod recent_unfolds_the_rest_of_the_tabs_kept_in_place;
mod renaming_a_folder_renames_it_where_its_childrens_inspection_names_it;
mod renaming_a_row_edits_its_name_in_place;
mod renaming_a_row_on_a_phone_edits_it_in_place;
mod renaming_one_row_of_many_lays_out_and_paints_only_around_it;
mod renaming_one_row_of_many_wakes_only_what_reads_that_row;
mod reopening_a_folder_shows_its_children_at_once;
mod rows_are_selected_by_touch_and_acted_on_from_the_bar_beneath_them;
mod rows_sorted_by_size_stay_under_a_finger_until_it_lifts;
mod search_on_a_phones_page_asks_where_to_go_and_opens_it;
mod several_links_are_unlinked_and_several_deleted_blocks_restored_together;
mod several_rows_are_carried_among_their_siblings_in_their_order;
mod several_rows_dropped_into_a_folder_or_moved_to_a_workspace_all_go_there;
mod sorting_a_folder_lists_it_sorted_and_leaves_its_order_alone;
mod the_account_is_one_press_away_beside_the_files_filter;
mod the_account_s_system_blocks_are_reached_from_the_bottom_of_the_files;
mod the_add_card_points_at_the_pages_tab_and_a_press_beside_it_cancels;
mod the_files_are_shown_by_workspace_then_what_is_shared;
mod the_filter_keeps_what_it_found_in_content_until_the_next_letter_is_answered;
mod the_filter_lists_what_the_search_index_finds_in_content;
mod the_filter_looks_in_no_content_while_nobody_sees_the_files;
mod the_filter_shows_the_rows_that_match_and_what_holds_them;
mod the_first_add_menu_shows_once_the_picker_has_said_how_big_it_is;
mod the_first_page_offers_new_and_a_new_workspace;
mod the_folder_a_file_lies_in_takes_a_copy_of_it_beside_itself;
mod the_inspect_dialog_stays_on_a_narrow_screen;
mod the_menu_of_one_of_several_selected_rows_acts_on_them_all;
mod the_page_of_a_block_still_loading_says_so_and_never_that_it_is_empty;
mod the_page_of_a_section_says_what_would_be_listed_in_it;
mod the_selection_keys_stay_the_fields_while_a_row_is_renamed;
mod the_shells_tabs_shown_last_come_first_and_open_from_there;
mod tiles_in_large_icons_take_drops_as_rows_do;
mod undo_in_the_filter_stays_with_it;
mod undo_takes_back_what_was_done_to_the_files_here;
mod unfiled_lists_what_no_one_placed_and_moves_the_unused_to_recently_deleted;
mod unfileds_page_takes_what_is_new_and_what_is_moved_there;
mod what_a_drag_would_do_is_said_beneath_what_is_dragged;
mod what_is_typed_in_the_filter_keeps_it_in_view_above_many_hits;
mod what_was_done_to_the_files_is_told_with_undo_beside_it;

struct Fixture {
    test: BeuiTest<FileTreeRoot>,
    host: Host,
}

impl Fixture {
    /// Has the shell keep `tabs`, each the numbers of its documents, as those closed last.
    fn keep_closed(&mut self, tabs: &[&[u128]]) {
        use be_sdk_beui::be_block_content::{EditorView, ViewRef};
        use be_sdk_beui::beui::dock::{DockState, DockingSnapshot, TabId};
        use be_sdk_beui::{Recent, RecentTab, SavedDockLayout, SavedDocument};
        let document = |number: &u128| SavedDocument {
            tab: *number as u64,
            view: ViewRef::new(Uuid::from_u128(1000 + number)),
            block: Uuid::from_u128(*number),
            block_type: PLAIN,
            editor: None,
            drawn_by: Uuid::nil(),
            page: false,
        };
        let layout = DockingSnapshot::<TabId>::new(DockState::default(), []);
        let closed = tabs.iter().map(|tab| RecentTab {
            documents: tab.iter().map(document).collect(),
            layout: SavedDockLayout::of(&layout),
        });
        let recent = Recent {
            open: Vec::new(),
            closed: closed.collect(),
        };
        let mut kept = EditorView::document(None);
        let edit = kept
            .root()
            .set_view_state(None, Some(&recent), 1, Uuid::nil())
            .expect("it is written");
        kept.apply(&edit.expect("it is new"));
        self.test.hold(Some(SHELL), kept);
    }

    fn settle(&mut self) {
        self.test.run();
    }

    /// What it asked of the host's blocks, without the ids it gave its changes (`changes`).
    fn asked(&mut self) -> Vec<(Uuid, BlockCommand)> {
        let mut asked = self.test.take_block_commands();
        for change in asked
            .iter_mut()
            .filter_map(|(_, command)| change_of(command))
        {
            *change = Uuid::nil();
        }
        asked
    }

    /// The host says what the blocks `container` lists take, each with nothing inside.
    fn sizes<const N: usize>(&mut self, container: Uuid, sizes: [(Uuid, u64); N]) {
        let sizes = sizes.map(|(block_id, own)| be_sdk_beui::BlockSize {
            block_id,
            own,
            tree: own,
        });
        self.host
            .set_sizes(be_sdk_beui::BlockQuery::References(container), sizes);
        self.settle();
    }

    fn choose(&mut self, block: Uuid, label: &str) {
        self.open_menu(block);
        self.click_item(label);
    }

    /// Chooses `label` under the menu's More.
    fn choose_more(&mut self, block: Uuid, label: &str) {
        self.open_menu(block);
        self.click_item("More");
        self.click_item(label);
    }

    fn open_menu(&mut self, block: Uuid) {
        let pos = self
            .test
            .rect_of(&format!("file-tree.{block}.row"))
            .center();
        self.test.step(vec![Input::PointerMoved(pos)]);
        self.test.step(vec![Input::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: true,
        }]);
        self.test.step(vec![Input::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: false,
        }]);
        self.settle();
    }

    fn on_page(&self) -> bool {
        self.test
            .document()
            .find_test_id("file-tree.page")
            .is_some()
    }

    fn new(&mut self) {
        match self.on_page() {
            true => self.test.click("file-tree.new"),
            false => self.test.pick_menu("file-tree.new"),
        }
        self.settle();
    }

    /// Shows a page as a list, `compact` or `comfortable`, or as a grid, `small` or `large`.
    fn show_as(&mut self, size: &str) {
        if self.on_page() {
            let display = match size {
                "small" | "large" => "grid",
                _ => "list",
            };
            self.test.click(format!("file-tree.display.{display}"));
            self.settle();
        }
        self.arrange(&format!("file-tree.size.{size}"));
    }

    fn sort_by(&mut self, sort: &str) {
        self.arrange(&format!("file-tree.sort.{sort}"));
    }

    fn arrange(&mut self, choice: &str) {
        match self.on_page() {
            true => {
                self.test.click("file-tree.order");
                self.settle();
                self.test.click(format!("view.{choice}"));
            }
            false => self.test.pick_menu(choice),
        }
        self.settle();
    }

    fn click_item(&mut self, label: &str) {
        let document = self.test.document();
        let item = document
            .root()
            .and_then(|root| open_item(&document, root, label, false))
            .unwrap_or_else(|| panic!("an open menu offers {label}"));
        drop(document);
        self.test.click(item);
        self.settle();
    }

    fn offers(&self, label: &str) -> bool {
        let document = self.test.document();
        document
            .root()
            .and_then(|root| open_item(&document, root, label, false))
            .is_some()
    }

    fn says(&self, words: &str) -> bool {
        let document = self.test.document();
        document
            .root()
            .is_some_and(|root| says_within(&document, root, words))
    }

    fn row(&self, block: Uuid) -> be_sdk_beui::beui::Rect {
        self.test.rect_of(&format!("file-tree.{block}.row"))
    }

    /// The middle of each row that lists `block`.
    fn places(&self, block: Uuid) -> Vec<Pos2> {
        let document = self.test.document();
        let rows = document.find_test_ids(&format!("file-tree.{block}.row"));
        rows.into_iter()
            .filter_map(|row| Some(document.node_rect(row)?.center()))
            .collect()
    }

    /// Lifts the row of `block` and carries it out of the files, from where the host moves it.
    fn lift(&mut self, block: Uuid) {
        self.lift_at(self.row(block).center());
    }

    fn lift_at(&mut self, from: Pos2) {
        self.test.down(from, PointerButton::Primary);
        self.test.hover(from + Vec2::new(0.0, 4.0));
        self.test.hover(from + Vec2::new(0.0, 10.0));
        self.test.hover(Pos2::new(-20.0, from.y));
        self.settle();
    }

    /// Carries the row lifted to `to`: whether it can go there.
    fn carry(&mut self, to: Pos2) -> bool {
        self.test.drag_own(to, false);
        self.test.run();
        self.test.said().accepts_drag
    }

    /// Carries a block over the files from elsewhere: whether it can go where it is.
    fn arrive(&mut self, block: Uuid, to: Pos2) -> bool {
        self.test.drag_block(to, block, PLAIN, false);
        self.test.run();
        self.test.said().accepts_drag
    }

    /// Carries `block` in at `to` as another page of the files does, out of the list it is in
    /// there, and drops it there, or not. Says whether that takes it.
    fn arrive_from(
        &mut self,
        block: Uuid,
        listed_in: Option<ListedIn>,
        to: Pos2,
        dropped: bool,
        action: DropAction,
    ) -> bool {
        let blocks = Blocks {
            blocks: vec![ClipBlock {
                id: block,
                organization: None,
                block_type: PLAIN,
                title: "Carried".to_owned(),
                listed_in,
            }],
        };
        let items = vec![blocks.to_item()];
        self.test.drag_items(to, items, dropped, action);
        self.test.run();
        self.test.said().accepts_drag
    }

    fn put_down(&mut self, at: Pos2) {
        self.test.drag_own(at, true);
        self.test.run();
        self.test.up(at, PointerButton::Primary);
        self.settle();
    }

    fn opened(&mut self) -> Vec<Uuid> {
        self.test
            .take_opens()
            .into_iter()
            .map(|open| open.block_id)
            .collect()
    }
}

/// What the host answers once it made `copy`.
fn copied(copy: Uuid) -> Result<Option<be_sdk_beui::ImportedBlock>, be_sdk_beui::Failure> {
    Ok(Some(be_sdk_beui::ImportedBlock {
        block_id: copy,
        block_type: PLAIN,
        name: None,
    }))
}

/// The id `command` goes by, for one an editor takes back.
fn change_of(command: &mut BlockCommand) -> Option<&mut Uuid> {
    match command {
        BlockCommand::Delete { change, .. }
        | BlockCommand::Move { change, .. }
        | BlockCommand::Reorder { change, .. }
        | BlockCommand::Restore { change }
        | BlockCommand::Place { change, .. } => Some(change),
        BlockCommand::Define { change, .. } => change.as_mut(),
        _ => None,
    }
}

type Reply = be_sdk_test::Reply<be_sdk_beui::Stepped>;

/// The one step of its changes asked of the host since the last, if any: which it takes back
/// (`true`) or makes again.
fn step_asked(fixture: &mut Fixture) -> Option<(Vec<Uuid>, bool, Reply)> {
    let steps = fixture.test.take_requests_where(|call| match call {
        HostCall::StepChanges {
            reply,
            changes,
            undone,
        } => Ok((changes, undone, reply)),
        other => Err(other),
    });
    assert!(steps.len() < 2, "one step is asked for at a time");
    steps.into_iter().next()
}

fn answer_step(fixture: &mut Fixture, reply: Reply, stepped: be_sdk_beui::Stepped) {
    fixture.test.answer(reply, stepped);
    fixture.settle();
}

/// Pastes `block` on `folder` from its row menu, the host answering
/// `cut_from` and whether the block itself is `moved` from there.
fn paste_into_folder(
    fixture: &mut Fixture,
    folder: Uuid,
    block: Uuid,
    cut_from: Option<Uuid>,
    moved: bool,
) {
    fixture.choose_more(folder, "Paste");
    let copied = Blocks {
        blocks: vec![ClipBlock {
            id: block,
            organization: None,
            block_type: PLAIN,
            title: "Notes".to_owned(),
            listed_in: None,
        }],
    };
    fixture.test.step(vec![Input::Paste(copied.to_item())]);
    fixture.settle();
    let asked = fixture
        .test
        .take_requests()
        .into_iter()
        .filter_map(|call| match call {
            be_sdk_test::HostCall::PasteBlocks {
                reply,
                blocks,
                parent,
                ..
            } => Some((reply, blocks, parent)),
            _ => None,
        })
        .collect::<Vec<_>>();
    let [(reply, blocks, parent)]: [_; 1] = asked
        .try_into()
        .unwrap_or_else(|asked: Vec<_>| panic!("the paste asks the host once, asked {asked:?}"));
    assert_eq!(
        (blocks, parent),
        (vec![block], be_sdk_beui::BlockParent::Block(folder)),
        "the clip goes into the folder the menu was opened on"
    );
    fixture.test.answer(
        reply,
        Ok(vec![be_sdk_beui::PastedBlock {
            block_id: block,
            block_type: PLAIN,
            moved,
            cut_from,
        }]),
    );
    fixture.settle();
}

const MY_FILES: Uuid = be_sdk_beui::be_block::my_files(Uuid::nil(), Uuid::nil());

fn files_workspace(host: &Host, inside: &[be_sdk_beui::BlockInfo]) -> be_sdk_beui::BlockInfo {
    use be_sdk_beui::be_block_content::BlockContent;
    use be_sdk_beui::{BlockInfo, BlockParent};
    assert_eq!(
        MY_FILES,
        be_sdk_beui::be_block::my_files(host.organization_id(), host.account_id())
    );
    let mut files = BlockInfo::new(MY_FILES, WorkspaceContent::CONTENT_TYPE, BlockParent::Root);
    files.author = Some(host.account_id());
    files.set_name("My files");
    files.references = inside.iter().map(|block| block.id).collect();
    files
}

fn my_files(fixture: &mut Fixture, inside: Vec<be_sdk_beui::BlockInfo>) -> Uuid {
    use be_sdk_beui::BlockQuery;
    let files = files_workspace(&fixture.host, &inside);
    fixture.host.set_blocks(BlockQuery::Roots, vec![files]);
    fixture.settle();
    fixture
        .host
        .set_blocks(BlockQuery::References(MY_FILES), inside);
    MY_FILES
}

const HOLDS_BLOCKS: be_sdk_beui::ChildOperations = be_sdk_beui::ChildOperations {
    add: true,
    delete: true,
    replace: true,
    reorder: true,
};

fn containers_hold_blocks(fixture: &mut Fixture) {
    containers(fixture, HOLDS_BLOCKS);
}

fn folders_zoom(fixture: &mut Fixture) {
    containers(fixture, be_sdk_beui::ChildOperations::default());
}

fn containers(fixture: &mut Fixture, children: be_sdk_beui::ChildOperations) {
    use be_sdk_beui::be_block_content::BlockContent;
    use be_sdk_beui::{BlockTypeDescriptor, Catalog, Press};
    let holding = |block_type: Uuid, name: &str| BlockTypeDescriptor {
        block_type,
        display_name: name.to_owned(),
        color: None,
        icon_codepoint: String::new(),
        children,
        press: Press::Zoom,
        plain_file: false,
        early: false,
    };
    fixture.test.catalog(Catalog {
        types: vec![
            holding(WorkspaceContent::CONTENT_TYPE, "Workspace"),
            holding(FolderContent::CONTENT_TYPE, "Folder"),
        ],
        templates: Vec::new(),
        editors: Vec::new(),
    });
}

fn editor() -> Fixture {
    editor_sized(None)
}

fn editor_sized(size: Option<Vec2>) -> Fixture {
    let tree = Uuid::new_v4();
    let test = BeuiTest::editing(tree).docked();
    let host = test.host().clone();
    let test = match size {
        Some(size) => test.with_size(size),
        None => test,
    };
    let mut fixture = Fixture { test, host };
    fixture.test.presence_visible(true);
    fixture.settle();
    fixture
}

fn viewed(view: EditorViewContent) -> Fixture {
    viewed_in(view, |test| test)
}

fn viewed_on_phone(view: EditorViewContent) -> Fixture {
    viewed_in(view, |test| {
        test.with_size(Vec2::new(390.0, 800.0)).on_phone()
    })
}

fn viewed_in(
    view: EditorViewContent,
    shape: impl FnOnce(BeuiTest<FileTreeRoot>) -> BeuiTest<FileTreeRoot>,
) -> Fixture {
    let tree = Uuid::new_v4();
    let host = Host::default();
    host.set_editable(true);
    host.set_view_block(Some(tree));
    let editor = open(&host, tree);
    let mut fixture = Fixture {
        test: shape(BeuiTest::new(editor).docked()),
        host,
    };
    fixture.test.hold(None, view);
    fixture.test.presence_visible(true);
    fixture.settle();
    fixture
}

const SHELL: Uuid = Uuid::from_u128(0x5e55);

/// The files of a shell whose tabs shown last hold the blocks numbered in `tabs`, named after their
/// numbers, whose views are numbered from 1000 on.
fn beside_tabs(phone: bool, tabs: &[&[u128]]) -> Fixture {
    use be_sdk_beui::be_block_content::{EditorView, VIEW_TYPE};
    use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
    let files = EditorView::document(None);
    let mut fixture = match phone {
        true => viewed_on_phone(files),
        false => viewed(files),
    };
    let own = fixture
        .test
        .editor()
        .view_block()
        .expect("the files have a view");
    let view = BlockInfo::new(own, VIEW_TYPE, BlockParent::Block(SHELL));
    fixture.host.set_blocks(BlockQuery::Block(own), vec![view]);
    fixture.keep_closed(tabs);
    let blocks = tabs.iter().flat_map(|tab| tab.iter());
    let blocks: Vec<BlockInfo> = blocks
        .map(|number| named_block(*number, PLAIN, MY_FILES, &format!("Note {number}")))
        .collect();
    my_files(&mut fixture, blocks.clone());
    fixture.settle();
    for block in blocks {
        fixture
            .host
            .set_blocks(BlockQuery::Block(block.id), vec![block]);
    }
    fixture.settle();
    fixture
}

/// The page of the container `info`, which holds `inside`.
fn page(info: BlockInfo, inside: Vec<BlockInfo>) -> Fixture {
    page_in(EditorViewContent::default(), info, inside)
}

/// `page`, on a view block that holds `view`.
fn page_in(view: EditorViewContent, info: BlockInfo, inside: Vec<BlockInfo>) -> Fixture {
    let mut fixture = page_unread(info, inside);
    fixture.test.hold(Some(PAGE_VIEW), view);
    fixture.settle();
    fixture
}

/// The page of `section` of the files, which lists `listed`.
fn section_page(section: FilesSection, listed: Vec<BlockInfo>, phone: bool) -> Fixture {
    let id = section.block(Uuid::nil(), Uuid::nil());
    let mut info = BlockInfo::new(id, section.block_type(), BlockParent::Root);
    info.metadata = section.metadata();
    info.access = AccessLevel::View;
    let mut fixture = page_shaped(info, Vec::new(), |test| match phone {
        true => test.with_size(Vec2::new(390.0, 800.0)).on_phone(),
        false => test,
    });
    fixture
        .test
        .hold(Some(PAGE_VIEW), EditorViewContent::default());
    for block in &listed {
        let used = BlockQuery::Backrefs(block.id);
        fixture.host.set_blocks(used, Vec::new());
    }
    fixture.host.set_blocks(section_query(section), listed);
    fixture.settle();
    fixture
}

/// `page`, whose view block is still being read.
fn page_unread(info: BlockInfo, inside: Vec<BlockInfo>) -> Fixture {
    page_shaped(info, inside, |test| test)
}

fn page_shaped(
    info: BlockInfo,
    inside: Vec<BlockInfo>,
    shape: impl FnOnce(BeuiTest<FileTreeRoot>) -> BeuiTest<FileTreeRoot>,
) -> Fixture {
    let host = Host::default();
    host.set_editable(true);
    host.set_view_block(Some(PAGE_VIEW));
    let id = info.id;
    let test = shape(BeuiTest::new(open(&host, id)).docked());
    let mut fixture = Fixture { test, host };
    let references = BlockQuery::References(id);
    fixture.host.set_blocks(BlockQuery::Block(id), vec![info]);
    fixture.host.set_blocks(references, inside);
    containers_hold_blocks(&mut fixture);
    fixture
}

const PAGE_VIEW: Uuid = Uuid::from_u128(0x9a9e);

fn phone() -> Fixture {
    let tree = Uuid::new_v4();
    let test = BeuiTest::editing(tree)
        .docked()
        .with_size(Vec2::new(390.0, 800.0))
        .on_phone();
    let host = test.host().clone();
    let mut fixture = Fixture { test, host };
    fixture.settle();
    fixture
}

fn across(row: be_sdk_beui::beui::Rect, fraction: f32) -> Pos2 {
    Pos2::new(row.center().x, row.top() + row.height() * fraction)
}

fn named_block(id: u128, block_type: Uuid, parent: Uuid, name: &str) -> be_sdk_beui::BlockInfo {
    let mut block = be_sdk_beui::BlockInfo::new(
        Uuid::from_u128(id),
        block_type,
        be_sdk_beui::BlockParent::Block(parent),
    );
    block.set_name(name);
    block
}

fn folder_of(
    fixture: &mut Fixture,
    id: u128,
    name: &str,
    inside: Vec<be_sdk_beui::BlockInfo>,
) -> be_sdk_beui::BlockInfo {
    use be_sdk_beui::be_block_content::BlockContent;
    let mut folder = named_block(id, FolderContent::CONTENT_TYPE, MY_FILES, name);
    folder.references = inside.iter().map(|block| block.id).collect();
    fixture
        .host
        .set_blocks(be_sdk_beui::BlockQuery::References(folder.id), inside);
    folder
}

fn expand(
    fixture: &mut Fixture,
    folder: &be_sdk_beui::BlockInfo,
    inside: Vec<be_sdk_beui::BlockInfo>,
) {
    fixture
        .test
        .click(format!("file-tree.{}.chevron", folder.id));
    fixture
        .host
        .set_blocks(be_sdk_beui::BlockQuery::References(folder.id), inside);
    fixture.settle();
}

const PLAIN: Uuid = Uuid::from_u128(1);

const LISTINGS: [&str; 2] = ["file-tree.files", "file-tree.page"];

fn open_item(document: &Document, node: NodeId, label: &str, open: bool) -> Option<Pos2> {
    let open = match document.node_kind(node) {
        "overlay" => document.node_detail(node).as_deref() == Some("open"),
        // What lists the rows is within the overlay of its menu.
        _ => open && !(document.node_test_ids(node).iter()).any(|id| LISTINGS.contains(&&**id)),
    };
    let text = document.node_detail(node).unwrap_or_default();
    if open && document.node_kind(node) == "text" && text.trim_matches('"') == label {
        return document.node_rect(node).map(|rect| rect.center());
    }
    document
        .children(node)
        .into_iter()
        .find_map(|child| open_item(document, child, label, open))
}

fn says_within(document: &Document, node: NodeId, words: &str) -> bool {
    document
        .arena
        .kind_of(node)
        .is_some_and(|text| document.text(text).contains(words))
        || document
            .children(node)
            .into_iter()
            .any(|child| says_within(document, child, words))
}

struct Listed {
    fixture: Fixture,
    folder: BlockInfo,
    inside: [BlockInfo; 4],
}

/// A folder of four blocks, open.
fn listed() -> Listed {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let folder = Uuid::from_u128(4);
    let inside = [
        named_block(5, PLAIN, folder, "First"),
        named_block(6, PLAIN, folder, "Second"),
        named_block(7, PLAIN, folder, "Third"),
        named_block(8, PLAIN, folder, "Fourth"),
    ];
    let folder = folder_of(&mut fixture, 4, "Folder", inside.to_vec());
    my_files(&mut fixture, vec![folder.clone()]);
    fixture.settle();
    expand(&mut fixture, &folder, inside.to_vec());
    Listed {
        fixture,
        folder,
        inside,
    }
}

fn click_with(fixture: &mut Fixture, block: Uuid, held: Modifiers) {
    let at = fixture.row(block).center();
    fixture.test.step(vec![Input::Modifiers(held)]);
    fixture.test.click(at);
    fixture.test.step(vec![Input::Modifiers(Modifiers::NONE)]);
    fixture.settle();
}

/// The ids of the changes asked of the host since the last.
fn changes(fixture: &mut Fixture) -> Vec<Uuid> {
    let mut asked = fixture.test.take_block_commands();
    let ids = (asked.iter_mut()).filter_map(|(_, command)| change_of(command).copied());
    ids.collect()
}

fn press(fixture: &mut Fixture, key: Key, modifiers: Modifiers) {
    fixture.test.key(key, modifiers);
    fixture.settle();
}

/// The step `key` asks for, which the host answers with `stepped`.
fn step(fixture: &mut Fixture, key: Key, stepped: Stepped) -> Option<(Vec<Uuid>, bool)> {
    press(fixture, key, Modifiers::CTRL);
    let (changes, undone, reply) = step_asked(fixture)?;
    answer_step(fixture, reply, stepped);
    Some((changes, undone))
}

/// Files dragged, deleted and renamed, each an act: what the first two asked for.
fn acts(fixture: &mut Fixture) -> [Vec<Uuid>; 2] {
    containers_hold_blocks(fixture);
    let folder = folder_of(fixture, 4, "Folder", Vec::new());
    let [first, second, third] = [(5, "First"), (6, "Second"), (7, "Third")]
        .map(|(id, name)| named_block(id, PLAIN, MY_FILES, name));
    let rows = vec![folder.clone(), first.clone(), second.clone(), third.clone()];
    my_files(fixture, rows);
    fixture.settle();

    click_with(fixture, first.id, Modifiers::NONE);
    click_with(fixture, second.id, Modifiers::CTRL);
    changes(fixture);
    fixture.lift(first.id);
    let middle = fixture.row(folder.id).center();
    assert!(fixture.carry(middle));
    fixture.put_down(middle);
    let dragged = changes(fixture);
    fixture.choose(third.id, "Delete");
    let deleted = changes(fixture);
    fixture.choose(third.id, "Rename");
    fixture.test.type_text("Last");
    fixture.settle();
    press(fixture, Key::Enter, Modifiers::NONE);
    assert_eq!(fixture.test.take_renames().len(), 1);
    let acts = [dragged, deleted];
    assert_eq!([2, 1], acts.each_ref().map(Vec::len));
    acts
}

const CHECKLIST: Uuid = Uuid::from_u128(0x71);
const CANVAS: Uuid = Uuid::from_u128(0x72);
const TEXT: Uuid = Uuid::from_u128(0x73);

/// The types, each with an icon and a colour of its own, and a template of each but the folder's.
fn kinds() -> be_sdk_beui::Catalog {
    use be_sdk_beui::beui::icons::{Glyph, ICON_FILE_TEXT, ICON_FOLDER, ICON_LIST, ICON_PEN_TOOL};
    use be_sdk_beui::{BlockTypeDescriptor, Catalog, Press};
    let kind = |block_type, name: &str, icon: Glyph, color, press| BlockTypeDescriptor {
        block_type,
        display_name: name.to_owned(),
        color: Some(color),
        icon_codepoint: icon.as_str().to_owned(),
        children: match press {
            Press::Zoom => HOLDS_BLOCKS,
            _ => Default::default(),
        },
        press,
        plain_file: false,
        early: false,
    };
    let made = |block_type, name: &str, icon: Glyph, common| be_sdk_beui::TemplateDescriptor {
        editor: block_type,
        template: "main".to_owned(),
        block_type,
        name: name.to_owned(),
        icon_codepoint: icon.as_str().to_owned(),
        category: be_sdk_beui::TemplateCategory::Regular,
        common: Some(common),
        file: None,
    };
    Catalog {
        types: vec![
            kind(
                WorkspaceContent::CONTENT_TYPE,
                "Workspace",
                ICON_FOLDER,
                [150, 160, 180],
                Press::Zoom,
            ),
            kind(
                FolderContent::CONTENT_TYPE,
                "Folder",
                ICON_FOLDER,
                [176, 120, 220],
                Press::Zoom,
            ),
            kind(
                CHECKLIST,
                "Checklist",
                ICON_LIST,
                [226, 92, 138],
                Press::Open,
            ),
            kind(CANVAS, "Canvas", ICON_PEN_TOOL, [196, 160, 52], Press::Open),
            kind(TEXT, "Text", ICON_FILE_TEXT, [226, 92, 138], Press::Open),
        ],
        templates: vec![
            made(TEXT, "Text", ICON_FILE_TEXT, 1),
            made(CANVAS, "Canvas", ICON_PEN_TOOL, 2),
            made(CHECKLIST, "Checklist", ICON_LIST, 3),
        ],
        editors: Vec::new(),
    }
}

/// A folder in My files, and what it holds.
fn house_move() -> (BlockInfo, Vec<BlockInfo>) {
    let mut folder = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "House move");
    let mut flat = named_block(15, FolderContent::CONTENT_TYPE, folder.id, "Old flat");
    flat.references = vec![Uuid::from_u128(20), Uuid::from_u128(21)];
    let mut plan = named_block(11, CANVAS, folder.id, "Floor plan");
    let hash = vec![
        213, 7, 18, 29, 4, 103, 136, 119, 136, 136, 119, 136, 119, 136, 119, 120, 136, 4, 135, 112,
        247,
    ];
    let (width, height) = (320, 180);
    plan.metadata.insert(
        &THUMBHASH,
        &Thumbhash {
            hash,
            width,
            height,
        },
    );
    let mut movers = named_block(13, TEXT, Uuid::from_u128(40), "Things to tell the movers");
    movers.access = AccessLevel::View;
    let inside = vec![
        named_block(10, CHECKLIST, folder.id, "Packing list"),
        plan,
        movers,
        flat,
    ];
    folder.references = inside.iter().map(|block| block.id).collect();
    (folder, inside)
}
fn shown_at(size: Vec2) -> Fixture {
    let (folder, inside) = house_move();
    let flat = inside[3].clone();
    let above = files_workspace(&Host::default(), std::slice::from_ref(&folder));
    let mut fixture = page_shaped(folder.clone(), inside, |test| {
        for block in [
            above,
            folder,
            flat.clone(),
            named_block(20, TEXT, flat.id, "Meter readings"),
            named_block(21, CANVAS, flat.id, "Plan"),
        ] {
            test.store().add_block(block);
        }
        match size.x < 400.0 {
            true => test.with_size(size).on_phone(),
            false => test.with_size(size),
        }
    });
    fixture.test.catalog(kinds());
    fixture
        .test
        .hold(Some(PAGE_VIEW), EditorViewContent::default());
    fixture.settle();
    fixture
}
