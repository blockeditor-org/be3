use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use std::cell::{Cell, RefCell};

use be_sdk_beui::{
    AppEditor, BeuiRoot, ChildBlock, ChildBlockHandle, ChildContent, ChildMode, ChildState,
    ChildTarget, Editor,
};
use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;
use uuid::Uuid;

use crate::BeuiTest;
use crate::prelude::*;
use crate::test_editor;
use be_sdk_api::{
    DockArranged, DockBarPlacement, DockHosted, DockMessage, DockPlacedBar, DockRequest,
    DockTabPath, DockUpdate,
};
use be_sdk_beui::be_block::DisplaySettings;
use be_sdk_beui::be_block::{
    DisplaySettingsContent, Settings, SettingsContent, SettingsProfile, SettingsProfileContent,
};
use be_sdk_beui::be_block_content::Root as _;
use be_sdk_beui::{BlockFilter, EditorExt, PickAnchor, PickedBlock};
use be_sdk_beui::{BlockInfo, BlockParent};
use beui::Rect;

mod a_block_is_followed_only_while_something_reads_it;
mod a_blocks_agent_is_made_rotated_and_removed_through_the_host;
mod a_canvas_that_moves_after_the_first_frame_has_its_items_right_in_that_frame;
mod a_child_block_hears_what_its_childs_bar_asked_for;
mod a_child_block_reports_its_placement_and_follows_its_status;
mod a_dismissed_pick_that_makes_a_block_leaves_the_keys_to_its_page;
mod a_dock_bar_lifted_by_its_grip_draws_above_a_hosted_window;
mod a_dock_whose_settings_may_open_later_keeps_nothing_until_they_do;
mod a_dropped_edit_is_made_again_though_the_editor_declares_nothing_new;
mod a_failed_paste_of_blocks_is_reported;
mod a_failed_pick_is_reported_and_never_answers_the_editor;
mod a_fetched_body_reaches_the_editor_in_the_chunks_it_arrived_in;
mod a_floating_overlay_covers_only_the_children_painted_beneath_it;
mod a_gesture_cancelled_before_the_host_takes_it_leaves_no_edit;
mod a_hosted_window_keeps_its_place_when_a_dock_bar_moves_the_docks_area;
mod a_join_editors_frame_offers_nothing_on_content_it_does_not_hold;
mod a_joined_dock_built_again_comes_back_in_the_layout_this_device_kept;
mod a_joined_dock_opens_on_the_tab_it_was_kept_with_though_others_are_new;
mod a_joined_docks_layout_is_kept_on_this_device_and_every_instance_follows_it;
mod a_layout_kept_while_joined_comes_back_in_a_standalone_dock;
mod a_link_names_its_blocks_type_once_the_types_come;
mod a_list_row_handed_another_block_shows_no_preview_of_the_last;
mod a_name_the_host_refuses_goes_back_to_the_one_it_gave;
mod a_pick_for_another_block_at_the_same_button_opens_in_the_first_ones_place;
mod a_pick_that_makes_a_block_is_let_finish_though_another_is_asked;
mod a_placed_window_hears_its_status_and_is_asked_to_close;
mod a_popped_out_bar_stays_above_a_window_raised_over_it_until_covered;
mod a_preview_draws_its_text_at_the_usual_size_whatever_the_persons;
mod a_resized_editors_content_is_placed_in_that_frame_and_wants_no_other;
mod a_shortcut_on_punctuation_reaches_the_editor;
mod a_standalone_docks_layout_is_kept_on_this_device_and_every_instance_follows_it;
mod an_actions_label_and_where_the_focus_is_reach_the_host;
mod an_app_timer_runs_on_the_tests_clock;
mod an_artifact_waiting_on_its_source_is_made_with_newer_settings;
mod an_editor_beside_another_is_judged_by_its_own_host;
mod an_editor_cannot_write_in_the_log_of_another_apps_block;
mod an_editor_closed_as_it_edits_says_so_before_it_goes;
mod an_editor_closed_before_the_host_takes_its_edits_stays_closed;
mod an_editor_closed_with_more_edits_than_a_window_sends_them_all;
mod an_editor_describes_its_actions_to_the_host_and_runs_one_it_asks_for;
mod an_editor_opens_a_link_through_its_host;
mod an_editor_whose_dock_comes_after_it_was_docked_joins_with_it;
mod an_editor_with_no_block_of_its_own_picks_into_unfiled;
mod an_editors_canvas_below_a_bar_shows_the_world_where_the_hosts_camera_puts_it;
mod an_editors_messages_to_the_shell_keep_the_order_it_made_them_in;
mod an_event_goes_to_the_component_shown_by_what_came_with_it;
mod an_input_capture_starts_anew_each_time_it_is_listened_for;
mod ctrl_z_in_a_text_field_is_left_to_the_field;
mod ctrl_z_undoes_a_block_that_owns_its_frame_without_a_top_bar;
mod ctrl_z_undoes_the_block_through_the_frames_undo;
mod dragging_a_popped_out_bars_grip_lifts_it_out_of_its_window_and_opens_no_menu;
mod editors_that_opened_and_closed_leave_nothing_in_their_app;
mod edits_from_elsewhere_land_in_order;
mod every_failure_an_editor_reports_reaches_the_host_in_order;
mod instances_whose_docks_hold_other_tabs_do_not_go_on_following_each_other;
mod keep_hosting_is_in_the_frame_menu_while_this_device_hosts_the_block;
mod keeping_one_kind_of_view_state_wakes_no_reader_of_another;
mod narrowing_one_kind_of_block_watch_keeps_the_others;
mod offline_the_peers_are_gone_and_back_online_nothing_is_left_to_send;
mod tapping_with_two_fingers_undoes_and_three_redoes;
mod text_on_a_canvas_keeps_its_size_whatever_text_size_the_person_has;
mod the_frame_offers_one_menu_on_a_phone_and_a_desktop_and_runs_what_is_picked;
mod the_menu_offers_close_only_to_a_framed_child;
mod the_menu_opens_the_command_palette;
mod two_editors_of_one_view_each_keep_an_entry_the_other_hears;
mod undo_at_a_session_restart_says_so_and_offers_version_history;
mod undo_in_the_menu_asks_the_host_for_a_block_it_cannot_open;
mod what_a_reader_of_a_block_edits_does_not_land;
mod what_a_viewer_asks_of_a_block_is_refused;
mod with_a_host_palette_the_menu_asks_the_host_for_it;

const SLIDE: Uuid = Uuid::from_u128(0x0001);
const SLIDE_TYPE: Uuid = Uuid::from_u128(0x0002);

struct ChildRoot;

#[component]
impl BeuiRoot for ChildRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Slide editor={editor} />
            </Root>
        }
    }
}

#[component]
fn Slide(editor: Editor) -> NodeId {
    let target = Some(ChildTarget::new(SLIDE, SLIDE_TYPE));
    view! {
        <Frame width=Size::Popover height={Size::Custom(180.0)}>
            <ChildBlock
                editor={editor}
                block={target}
                mode=ChildMode::Preview
            >|handle: ChildBlockHandle|
                <Status state={handle.state} />
            </ChildBlock>
        </Frame>
    }
}

#[component]
fn Status(state: ReadSignal<ChildState>) -> NodeId {
    let text = create_memo(move || {
        state.with(|state| match (state.placed, state.available) {
            (false, _) => "unplaced".to_owned(),
            (true, false) => "waiting".to_owned(),
            (true, true) => "available".to_owned(),
        })
    });
    view! {
        <Text @test_id={"child.status"}>{text}</Text>
    }
}

fn editor() -> BeuiTest<ChildRoot> {
    BeuiTest::editing(Uuid::new_v4())
}

fn status(test: &BeuiTest<ChildRoot>) -> String {
    let node = test
        .document()
        .find_test_id("child.status")
        .expect("the status text is in the tree");
    test.document()
        .node_detail(node)
        .expect("the status text has content")
        .trim_matches('"')
        .to_owned()
}

fn undoable_editor() -> (BeuiTest<ChildRoot>, Uuid) {
    let block = Uuid::new_v4();
    let mut test = BeuiTest::<ChildRoot>::editing(block).with_top_bar(false);
    test.set_histories([(
        block,
        be_sdk_beui::BlockHistory {
            head: None,
            can_undo: true,
            can_redo: false,
            ..Default::default()
        },
    )]);
    test.run();
    (test, block)
}

fn settings_here<A: BeuiRoot + AppEditor>(
    test: &mut BeuiTest<A>,
    display: DisplaySettingsContent,
) -> Uuid {
    let settings = BlockInfo::new(Uuid::new_v4(), Settings::CONTENT_TYPE, BlockParent::Root);
    settings_named_here(test, settings, display)
}

/// `settings_here`, in the account's settings block `listed`.
fn settings_named_here<A: BeuiRoot + AppEditor>(
    test: &mut BeuiTest<A>,
    listed: BlockInfo,
    display: DisplaySettingsContent,
) -> Uuid {
    let client = test.host().client_id();
    let (profile, held) = (Uuid::new_v4(), Uuid::new_v4());
    let settings = listed.id;
    let store = test.store();
    store.add_block(listed);
    store.add_block(BlockInfo::new(
        profile,
        SettingsProfile::CONTENT_TYPE,
        BlockParent::Block(settings),
    ));
    store.add_block(BlockInfo::new(
        held,
        DisplaySettings::CONTENT_TYPE,
        BlockParent::Block(profile),
    ));
    let mut own = SettingsContent::default();
    own.apply(&Settings::add_profile(client, profile));
    store.hold(Some(settings), own);
    let mut kinds = SettingsProfileContent::default();
    kinds.apply(&SettingsProfile::set_kind(
        DisplaySettings::CONTENT_TYPE,
        held,
    ));
    store.hold(Some(profile), kinds);
    store.hold(Some(held), display);
    test.run();
    held
}

const STANDALONE_TYPE: Uuid = Uuid::from_u128(0x0b43);

thread_local! {
    static STANDALONE_LAYOUTS: std::cell::RefCell<Vec<beui::dock::DockingLayout<u64>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

struct StandaloneRoot;

#[component]
impl BeuiRoot for StandaloneRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        use beui::dock::{DockBar, DockBarPlacement, DockEdge};
        use beui::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout};
        let _ = editor;
        let layout = DockingLayout::<u64>::new();
        STANDALONE_LAYOUTS.with(|layouts| layouts.borrow_mut().push(layout));
        view! {
            <Root>
                <Docking layout>
                    <DockSplit id="main">
                        <DockPane id="stage" bare=true>
                            <DockTab id=1u64 title="Stage">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockPane id="side">
                            <DockTab id=2u64 title="Notes">
                                <Frame />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                    <DockBar
                        id=3u64
                        parent=1u64
                        placement=DockBarPlacement::Over(DockEdge::Top, beui::dock::DockAlign::Center)
                    >
                        <Frame width={Size::Custom(120.0)} height={Size::Custom(24.0)} />
                    </DockBar>
                </Docking>
            </Root>
        }
    }
}

fn standalone(
    display: DisplaySettingsContent,
    docked: bool,
) -> (
    BeuiTest<StandaloneRoot>,
    Uuid,
    beui::dock::DockingLayout<u64>,
) {
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(STANDALONE_TYPE);
    let mut test = BeuiTest::<StandaloneRoot>::new(open(&host, Uuid::new_v4()));
    if docked {
        test = test.docked();
    }
    let held = settings_here(&mut test, display);
    let layout = STANDALONE_LAYOUTS
        .with(|layouts| layouts.borrow().last().copied())
        .expect("the editor made its dock");
    (test, held, layout)
}

fn kept_dock<A: BeuiRoot + AppEditor>(test: &BeuiTest<A>, display: Uuid) -> (String, Vec<u8>) {
    let root = test.content::<DisplaySettingsContent>(Some(display)).root();
    root.docks
        .iter()
        .map(|(key, layout)| (key.clone(), layout.clone()))
        .next()
        .expect("the editor keeps its dock's layout on this device")
}

/// A root that hosts an editor's dock: the layout tree as the editor sent it and the root changed it.
#[derive(Default)]
struct DockRoot(be_sdk_api::HeldTree);

impl DockRoot {
    fn hear(&mut self, messages: &[DockMessage]) {
        for message in messages {
            if let DockMessage::Edit(edit) = message {
                self.0.take(&edit.edit).expect("the editor sends a tree");
            }
        }
    }

    fn change(&mut self, put: Vec<be_sdk_api::DockTreeNode>) -> DockUpdate {
        let edit = self.0.change(put, Vec::new()).expect("it is still a tree");
        DockUpdate::Edit(edit.expect("something changes"))
    }

    /// The node of the tab the editor knows as `key`.
    fn tab(&self, key: &str) -> be_sdk_api::DockTreeNode {
        let id = be_sdk_api::DockNodeId::Own(format!("tab:{key}"));
        self.0.node(&id).expect("the tab is in the tree").clone()
    }
}

/// The root's dock shows the editor's `tabs`, the first with `bar` on it at `placement`.
fn hosted(tabs: &[u64], bar: u64, placement: DockBarPlacement) -> DockUpdate {
    let tabs: Vec<_> = tabs.iter().copied().map(DockTabPath::own).collect();
    DockUpdate::Hosted(Some(DockHosted {
        arranged: DockArranged {
            bars: vec![DockPlacedBar {
                bar: DockTabPath::own(bar),
                owner: tabs.first().cloned(),
                placement,
                hidden: false,
                home: None,
                display: None,
            }],
            ..DockArranged::default()
        },
        tabs: tabs.clone(),
        focused: None,
        shown: None,
        visible: tabs,
        fullscreen: None,
        mode: be_sdk_api::DockMode::Tiled,
        covers: Vec::new(),
        areas: Vec::new(),
        windows: Vec::new(),
        pointed: None,
        called: None,
        carried: None,
    }))
}

/// The layout of its bars the editor last asked for.
fn arranged(messages: &[DockMessage]) -> Option<DockArranged> {
    let mut messages = messages.iter().rev();
    messages.find_map(|message| match message {
        DockMessage::Request(request) => match &request.request {
            DockRequest::Arrange(arranged) => Some(arranged.clone()),
            _ => None,
        },
        _ => None,
    })
}

test_editor!(ChildRoot);
test_editor!(StandaloneRoot);

thread_local! {
    static PICKED: RefCell<Vec<(&'static str, Uuid)>> = const { RefCell::new(Vec::new()) };
}
struct Picks;
fn pick(editor: Editor, what: &'static str) {
    let filter = BlockFilter {
        name: what.to_owned(),
        ..BlockFilter::default()
    };
    editor.pick_block(filter, PickAnchor::Rect(Rect::ZERO), move |picked| {
        PICKED.with_borrow_mut(|all| all.push((what, picked.block_id)));
    });
}
#[component]
impl BeuiRoot for Picks {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <List spacing=Space::None>
                    <Button
                        label="First"
                        @test_id="first"
                        on_click={move || pick(editor, "first")}
                    />
                    <Button
                        label="Second"
                        @test_id="second"
                        on_click={move || pick(editor, "second")}
                    />
                </List>
            </Root>
        }
    }
}
fn picked(block_id: Uuid) -> be_sdk_beui::BlockPick {
    Ok(Some(PickedBlock {
        block_id,
        block_type: Uuid::nil(),
        linked: false,
        name: None,
        placed: None,
        at: None,
    }))
}
test_editor!(Picks);
