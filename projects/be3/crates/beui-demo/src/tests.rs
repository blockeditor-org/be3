use be_sdk_test::DocumentTest;
use be_sdk_test::prelude::*;
use beui::datetime::Date;
use beui::dock::{
    DockBodies, DockDeclaration, DockHostEvent, DockHostLink, DockHosted, DockMode, DockRequest,
    DockState, TabId,
};
use beui::native::Document;
use beui::{Input, NodeId, Pos2, Vec2, pos2, vec2};
use beui_host::native::build;

use super::*;
use crate::{DemoRoot, LoneRoot, PAGES, Page};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

mod a_back_swipe_carries_a_menu_page_out_of_its_sheet_or_lets_it_back;
mod a_back_swipe_let_go_fast_carries_the_page_off_at_its_speed;
mod a_banner_stands_over_what_it_speaks_of;
mod a_bar_carried_into_a_band_moves_the_bars_beside_its_slot_aside;
mod a_bar_floating_over_the_dock_stays_above_its_windows_which_keep_their_grip_off_its_band;
mod a_bar_hidden_from_its_grip_menu_takes_no_room_until_the_menu_shows_it;
mod a_bar_its_dock_lends_a_host_is_built_once_wherever_it_shows;
mod a_bar_its_dock_lends_a_host_shows_where_that_has_it_until_the_host_takes_it;
mod a_button_pointed_at_on_a_shaded_area_shows_it_in_every_theme;
mod a_card_opened_from_a_button_flips_above_it_near_the_bottom;
mod a_card_opened_from_a_button_opens_under_it_where_there_is_room;
mod a_card_opened_from_a_button_shifts_inside_a_narrow_window;
mod a_card_opened_from_a_button_stands_apart_in_the_light_theme;
mod a_card_pulled_out_of_its_list_floats_under_the_pointer_as_the_gap_closes;
mod a_chip_carried_out_of_its_bins_scroll_is_drawn_unclipped;
mod a_destructive_dialog_does_not_confirm_on_enter;
mod a_dialog_confirms_on_enter_from_its_field;
mod a_dialog_from_a_shortcut_points_at_its_tab_and_in_fullscreen_opens_at_the_top;
mod a_dialog_hangs_from_the_tab_that_opened_it;
mod a_dialog_on_a_narrow_screen_is_a_sheet_with_its_buttons_stacked;
mod a_dialog_showing_a_code_once_stays_on_a_scrim_press_as_a_window_and_as_a_sheet;
mod a_disabled_button_says_why_in_its_tooltip;
mod a_dock_dialog_dragged_by_its_bar_stays_where_it_was_left;
mod a_dock_dialog_in_a_window_of_its_own_draws_no_beak;
mod a_dock_dialog_on_a_phone_is_a_sheet;
mod a_dock_dialog_open_across_a_mode_change_moves_between_window_and_sheet;
mod a_dock_dialog_sheet_that_stays_on_an_outside_press_stays_on_a_scrim_press;
mod a_dock_dialog_whose_tab_shows_no_label_opens_at_the_top_of_its_panel;
mod a_dock_on_e_paper_cuts_a_strip_with_an_ellipsis_and_outlines_its_window;
mod a_docked_page_shown_fullscreen_covers_the_dock_until_escape;
mod a_document_carried_out_of_a_tab_of_two_shows_the_other_on_the_whole_page;
mod a_dragged_task_lifts_parts_its_neighbours_and_settles_where_it_is_dropped;
mod a_fade_shows_what_it_holds_at_its_opacity;
mod a_failure_shows_retry_and_retrying_waits_for_the_next_answer;
mod a_finger_has_48_points_for_everything_it_presses;
mod a_finger_on_a_text_has_its_menu_clear_of_it_on_a_phone;
mod a_fitted_sheet_holding_more_than_half_the_screen_rests_at_the_middle_stop;
mod a_fitted_sheet_pulled_past_its_top_carries_its_surface_to_the_bottom;
mod a_fixed_side_pane_keeps_its_width_when_the_window_resizes;
mod a_folder_selected_in_the_tree_leaves_the_open_file_marked;
mod a_fraction_wide_frame_keeps_its_width_where_its_parent_stretches;
mod a_frame_clips_what_sticks_out_of_it_by_its_round_corners;
mod a_frame_moves_turns_and_fades_what_it_holds;
mod a_joined_docks_bar_docks_along_the_edge_of_the_whole_dock;
mod a_link_in_a_text_shows_what_is_done_to_it_in_every_theme;
mod a_link_the_demo_is_opened_with_shows_the_page_it_names;
mod a_list_in_a_sheet_pulled_past_its_end_takes_the_sheets_field_and_button_with_it;
mod a_list_leaves_no_gap_for_a_hidden_frame;
mod a_list_with_nothing_offers_a_start_and_shows_a_bar_once_loading_takes_long;
mod a_long_menu_page_scrolls_to_the_row_the_keyboard_is_on;
mod a_long_press_on_the_code_of_a_sample_shows_its_selection_toolbar;
mod a_long_sheet_fades_its_content_and_bounces_as_a_panel;
mod a_menu_and_a_card_escape_the_frame_given_a_layer_space;
mod a_menu_grid_ticks_the_layout_last_picked;
mod a_menu_page_halfway_into_a_sheet_lies_over_the_dimmed_menu;
mod a_menu_page_in_a_sheet_is_there_at_once_with_motion_reduced;
mod a_menu_page_in_a_sheet_slides_in_and_out_and_the_sheets_height_goes_along;
mod a_menu_page_opens_in_place_of_the_menu_and_its_tree_follows_the_arrow_keys;
mod a_menu_page_opens_in_place_of_the_menu_in_a_sheet;
mod a_menu_widens_to_show_a_long_label_and_its_shortcut;
mod a_middle_press_in_a_text_area_marks_where_its_autoscroll_started;
mod a_modal_dialog_blocks_its_tab_and_stacks_a_nested_one;
mod a_modal_dock_dialog_sheet_stays_on_a_scrim_press_and_closes_on_escape;
mod a_narrow_pane_moves_its_labelled_pin_into_its_menu;
mod a_narrow_panes_clipped_tab_strip_fades_and_lists_every_tab_in_a_menu;
mod a_nested_dock_page_joins_the_demo_dock_as_a_locked_group;
mod a_nested_dock_saved_with_a_tab_moved_out_comes_back_once_it_joins_again;
mod a_page_and_its_form_fit_the_width_they_are_given;
mod a_page_carried_from_place_to_place_springs_the_dock_between_them;
mod a_page_carried_over_an_empty_pane_is_shown_in_it;
mod a_page_carried_over_another_shows_the_dock_as_each_drop_would_leave_it;
mod a_page_dropped_on_the_middle_of_a_pane_is_grouped_with_the_page_it_shows;
mod a_page_scrolled_on_e_paper_fades_no_edge;
mod a_page_sliding_over_another_on_e_paper_has_a_line_at_its_edge;
mod a_page_tab_dragged_along_its_bar_parts_the_tabs_it_passes;
mod a_page_that_stays_in_a_window_lies_on_its_own_plate;
mod a_pane_shows_its_tabs_as_icons_across_the_top_or_in_a_narrow_sidebar;
mod a_phones_bar_changes_all_the_way_as_its_page_slides;
mod a_popover_without_a_button_opens_over_what_it_is_given;
mod a_pull_that_scrolls_a_sheet_back_goes_on_to_lower_it_and_a_flick_carries_it_off;
mod a_read_only_text_area_keeps_its_text_when_typed_into;
mod a_row_dragged_to_a_place_moves_the_rows_between_and_a_chip_snaps_into_a_slot;
mod a_row_handed_another_item_shows_nothing_of_the_last_one;
mod a_sample_carries_the_source_it_was_written_with;
mod a_sample_shows_its_code_when_asked;
mod a_scroll_cut_short_on_its_way_goes_on_from_the_last_place;
mod a_scroll_goes_a_long_way_by_a_cut_and_on_with_a_finger;
mod a_scroll_goes_a_short_way_whole;
mod a_scroll_pulled_past_its_end_shows_it_as_its_face_draws_it;
mod a_scrollbar_shows_over_a_page_as_it_scrolls_and_widens_to_a_track_under_the_pointer;
mod a_scrolled_bar_over_a_phones_page_cuts_its_chosen_tool_to_its_round_end;
mod a_select_in_a_narrow_side_pane_lists_as_wide_as_itself_within_the_pane;
mod a_sheet_and_a_dialog_on_e_paper_dim_nothing_and_have_a_line;
mod a_sheet_closed_again_on_its_way_out_asks_once;
mod a_sheet_flicked_up_never_falls_behind_the_finger_nor_passes_its_stop;
mod a_sheet_handle_shows_its_focus_ring_when_tabbed_to;
mod a_sheet_let_go_slides_out_from_the_fingers_speed_and_a_finger_catches_it;
mod a_sheet_rises_from_the_bottom_on_a_phone;
mod a_show_with_a_fallback_swaps_the_one_child_a_frame_holds;
mod a_slow_diagonal_to_a_submenu_across_the_line_between_rows_keeps_it_open;
mod a_spacer_keeps_each_space_token_between_its_neighbours;
mod a_stage_gathers_the_panes_beside_it_on_a_phone;
mod a_status_bar_of_the_whole_dock_runs_under_every_pane;
mod a_sticky_header_stays_at_the_top_of_its_scroll;
mod a_swatch_button_rings_the_colour_picked;
mod a_tab_carried_into_another_panes_bar_parts_it_and_the_dock_closes_its_pane;
mod a_tab_carried_over_a_folder_shows_the_row_there_would_be;
mod a_tab_carried_to_a_panes_edge_parts_the_dock_while_its_panels_keep_their_size;
mod a_tab_dropped_in_the_middle_of_the_desk_fills_it_and_one_at_its_edge_splits_it;
mod a_tab_let_go_on_a_tool_bar_band_goes_home;
mod a_tab_shows_the_icons_and_the_number_of_its_documents;
mod a_table_lines_its_cells_up_under_its_columns;
mod a_tabs_pinned_action_sits_in_its_bar_tiled_and_stacked;
mod a_tapped_popover_opens_in_a_sheet;
mod a_tapped_select_opens_its_options_in_a_sheet;
mod a_task_carried_into_the_other_list_parts_it_where_it_would_land;
mod a_task_dragged_out_of_its_list_stays_in_it_at_the_end;
mod a_thumb_lifted_at_the_press_follows_the_mouse_while_a_finger_carries_the_other;
mod a_toast_on_a_narrow_window_wraps_rather_than_clipping;
mod a_toast_shows_over_an_open_dialog_and_takes_a_press;
mod a_toast_swiped_far_or_fast_flies_off_and_one_let_go_short_springs_back;
mod a_tool_bar_follows_its_grip_opens_a_band_and_springs_into_place;
mod a_tool_bar_moves_to_any_edge_of_its_pane_or_out_into_a_window;
mod a_tooltip_is_as_wide_as_its_label_up_to_a_cap;
mod a_tooltip_shows_when_its_control_takes_the_keyboard_focus;
mod a_tree_row_dragged_between_two_others_parts_them_and_moves_there;
mod a_tree_row_dropped_on_the_middle_of_a_folder_moves_inside_it;
mod a_wide_tab_dragged_along_its_strip_passes_a_narrow_one;
mod a_window_of_its_own_that_blocks_dims_its_owner_in_the_owners_window;
mod a_window_of_one_tab_of_two_documents_shows_both_as_it_is_carried;
mod an_alert_takes_the_focus_each_time_it_opens;
mod an_item_of_a_list_carried_shows_where_it_lands;
mod an_item_of_a_list_with_nothing_in_it_yet_is_drawn_as_one;
mod animations_paint_their_progress_and_instant_targets;
mod closing_the_rich_text_tab_disposes_its_editors;
mod control_flow_that_builds_one_node_fills_any_one_child_slot;
mod double_clicking_either_end_of_a_word_in_a_text_input_selects_it;
mod dragging_across_the_lines_of_a_long_list_selects_them;
mod each_movement_draws_its_easing_and_its_spring;
mod editing_a_tree_row_keeps_a_name_on_enter_or_a_click_away_and_escape_puts_it_back;
mod every_demo_page_paints_as_accepted;
mod every_demo_page_paints_as_accepted_on_a_phone;
mod every_placement_opens_on_its_side_of_the_anchor_lined_up_by_its_alignment;
mod everything_in_a_tool_bar_lines_up;
mod frames_reach_into_the_insets_around_them;
mod heading_for_a_submenu_across_another_row_keeps_it_open;
mod holding_alt_and_pressing_q_switches_between_recent_tabs;
mod holding_alt_moves_a_floating_demo_page_by_its_content;
mod instant_indicators_hold_still_and_resume;
mod near_the_windows_corner_a_placement_flips_and_shifts_clear_of_its_edges;
mod on_e_paper_what_is_chosen_is_black_and_what_is_pointed_at_is_outlined;
mod one_collection_shows_as_a_tree_a_list_or_icons;
mod overlapping_shapes_in_a_faded_frame_do_not_show_through_each_other;
mod paused_edits_wait_for_a_send_and_carry_presence;
mod pressable_content_fills_on_hover_and_opens_on_a_press;
mod reordered_tiles_glide_from_their_old_places_to_their_new_ones;
mod replacing_a_page_closes_the_dialogs_it_opened;
mod resting_on_another_row_on_the_way_to_a_submenu_opens_that_row_instead;
mod rich_text_styled_on_both_sides_converges_once_sent_both_ways;
mod seeded_input_keeps_the_demo_painting_settled_and_deterministic;
mod segments_ellipsize_without_room;
mod swiping_back_on_a_phone_shows_the_catalog_behind_the_page;
mod tabbing_through_every_page_shows_each_focus_ring_whole;
mod text_breaks_end_lines_and_breaking_anywhere_fills_them;
mod text_in_a_drawing_lands_where_a_text_node_puts_it;
mod text_twice_as_large_fits_what_holds_it;
mod the_arrow_keys_move_across_a_menu_grid_and_on_to_the_rows_below;
mod the_back_button_sample_goes_back_with_the_system;
mod the_backdrop_sample_dims_the_window_behind_its_panel;
mod the_bar_chart_sample_stacks_each_frame_and_picks_one;
mod the_catalog_is_locked_to_its_pane_until_unlocked_from_its_grip;
mod the_catalog_shows_a_page_in_place_of_the_one_shown_unless_ctrl_is_held;
mod the_code_of_a_sample_can_be_selected;
mod the_command_palette_ticks_what_a_menu_ticks;
mod the_demo_leaves_a_pane_saying_nothing_is_open;
mod the_demo_opens_every_page_from_its_catalog;
mod the_demo_pages_scroll_rather_than_spilling_off_a_small_window;
mod the_demo_paints_with_only_the_fonts_beui_carries;
mod the_demo_top_bar_fits_a_phone_wide_window;
mod the_editor_takes_on_a_theme_chosen_while_it_is_open;
mod the_focus_ring_of_a_tool_at_a_bars_end_lies_within_its_curve;
mod the_grid_sample_adds_up_the_costs_a_formula_names;
mod the_grid_sample_is_gone_over_typed_in_filled_and_pasted_into;
mod the_inspector_paints_the_component_shadow_tree;
mod the_inspector_paints_with_the_styled_components;
mod the_launcher_sample_narrows_its_programs_as_a_name_is_typed;
mod the_message_toast_sample_offers_its_actions;
mod the_nested_dock_pops_out_into_a_window_from_its_tabs_menu;
mod the_nested_docks_outline_keeps_the_other_tabs_out_until_their_group_is_unlocked;
mod the_on_screen_keyboard_opens_along_the_foot_of_its_fields_window;
mod the_on_screen_keyboard_opens_for_a_field_and_shows_what_its_modes_type;
mod the_overlay_sample_closes_on_escape_and_a_click_outside;
mod the_parting_sample_opens_a_gap_between_two_rows;
mod the_responsive_bar_holds_its_fields_and_the_page_begins_below_it;
mod the_rich_text_bar_styles_a_selection_and_shows_the_style_under_the_caret;
mod the_rich_text_page_renders_its_blocks_and_edits_them_through_them;
mod the_toolbar_sample_pins_what_fits_and_offers_the_rest;
mod the_tree_sample_opens_on_the_left_of_a_row_and_its_menu_from_its_button;
mod the_treemap_sample_goes_into_a_folder_and_back_out;
mod the_window_menu_cycles_a_groups_windows_hides_them_and_moves_one_to_the_other_area;
mod the_window_sample_floats_beside_its_button_where_nothing_opens_windows;
mod the_window_sample_opens_a_window_of_its_own_where_a_host_opens_windows;
mod the_windows_page_floats_its_windows_where_nothing_opens_any;
mod the_windows_page_opens_names_and_closes_top_level_windows;
mod tile_buttons_pick_one_of_a_row_of_pictures;
mod toasts_on_the_top_edge_stack_in_the_top_corner;
mod too_many_toasts_fold_into_a_count_and_a_long_one_is_cut_short;
mod two_tool_bars_on_one_edge_stack_and_a_bar_dropped_between_takes_that_place;
mod typing_a_fahrenheit_temperature_moves_the_celsius_one;
mod typing_in_a_menu_moves_to_the_item_its_letters_start;
mod waiting_for_data_shows_progress_until_it_arrives;

const TODAY: (i32, u8, u8) = (2026, 1, 15);

/// A host the dock lends its bars to, which holds them while `holds` says so and places each
/// through the bodies the dock gave it.
struct Lender {
    holds: OwnedSignal<Option<DockHosted>>,
    declared: RefCell<Option<DockDeclaration>>,
    bodies: RefCell<Option<DockBodies>>,
}

impl DockHostLink for Lender {
    fn declare(&self, declaration: DockDeclaration) {
        *self.declared.borrow_mut() = Some(declaration);
    }

    fn hosted(&self) -> Memo<Option<DockHosted>> {
        let holds = self.holds.read_only();
        create_memo(move || holds.get())
    }

    fn request(&self, _: DockRequest) {}

    fn listen(&self, _: Callback<DockHostEvent>) {}

    fn place(&self, bodies: DockBodies) {
        *self.bodies.borrow_mut() = Some(bodies);
    }

    fn withdraw(&self) {}
}

impl Lender {
    fn new() -> Rc<Self> {
        Rc::new(Self {
            holds: OwnedSignal::new(None),
            declared: RefCell::default(),
            bodies: RefCell::default(),
        })
    }

    fn declared(&self) -> DockDeclaration {
        let declared = self.declared.borrow();
        declared.clone().expect("the dock lends its bars")
    }

    fn hold(&self, state: DockState) {
        self.holds.set(Some(DockHosted {
            state,
            tabs: Vec::new(),
            focused: None,
            shown: None,
            visible: Vec::new(),
            fullscreen: None,
            mode: DockMode::Tiled,
            covers: Vec::new(),
            areas: Vec::new(),
            windows: Vec::new(),
            pointed: None,
            called: None,
            carried: None,
            unturned: Vec::new(),
        }));
    }

    /// Has the host show `bar`, for as long as the scope this answers.
    fn takes(&self, test: &mut DocumentTest, bar: TabId) -> Scope {
        let bodies = self.bodies.borrow().clone();
        let bodies = bodies.expect("the dock places its bars");
        beui::native::with_reactive_scope(&mut test.document_mut(), || {
            let placed = Scope::detached();
            placed.run(|| {
                bodies.body.call(bar);
                bodies.shows.call((bar, true));
                on_cleanup(move || bodies.shows.call((bar, false)));
            });
            placed
        })
    }
}

fn demo_document(today: Date) -> Document {
    build(move || {
        view! {
            <DemoRoot today />
        }
    })
}

fn alone_document(today: Date, page: Page) -> Document {
    build(move || {
        view! {
            <LoneRoot today page />
        }
    })
}
const WIDE: Vec2 = Vec2::new(1100.0, 800.0);
const REVEAL_TICKS: usize = 40;
const REVEAL_STEP: f32 = 120.0;
const CATALOG_X: f32 = 40.0;

fn demo(size: Vec2) -> DocumentTest {
    let (year, month, day) = TODAY;
    let mut test = DocumentTest::new(demo_document(Date::new(year, month, day)), size);
    pointed_at(&mut test, size);
    test
}

/// Has a screen a phone's size pointed at by finger.
fn pointed_at(test: &mut DocumentTest, size: Vec2) {
    if size.x.min(size.y) >= 480.0 {
        return;
    }
    test.context().preferences().set_layer(
        beui::PreferenceSource::System,
        beui::PreferenceLayer {
            pointer: Some(beui::MainPointer::Coarse),
            ..beui::PreferenceLayer::EMPTY
        },
    );
    test.frame(Vec::new());
}

fn demo_in(size: Vec2, theme: beui::ThemeKind) -> DocumentTest {
    let mut test = demo(size);
    themed(&mut test, theme);
    test
}

fn themed(test: &mut DocumentTest, theme: beui::ThemeKind) {
    test.context().preferences().set_layer(
        beui::PreferenceSource::Program,
        beui::PreferenceLayer {
            theme: Some(theme),
            ..beui::PreferenceLayer::EMPTY
        },
    );
    test.frame(Vec::new());
}

fn open_pointing_card(test: &mut DocumentTest) -> (beui::Rect, beui::Rect) {
    reveal(test, "demo.dialog.pointing");
    let button = test.rect_of("demo.dialog.pointing");
    test.click("demo.dialog.pointing");
    test.frame(Vec::new());
    test.settle();
    (button, test.rect_of("demo.pointing.card"))
}

fn alone(size: Vec2, page: Page) -> DocumentTest {
    let (year, month, day) = TODAY;
    let mut test = DocumentTest::new(alone_document(Date::new(year, month, day), page), size);
    pointed_at(&mut test, size);
    if page == Page::Overlays {
        // Its sample toasts slide in from the side before they rest.
        test.settle();
    }
    test
}

/// `page` by itself, in `theme`.
fn alone_in(size: Vec2, page: Page, theme: beui::ThemeKind) -> DocumentTest {
    let mut test = alone(size, page);
    themed(&mut test, theme);
    test
}

/// `page` by itself, or in the demo's dock where it needs one around it.
fn shown(size: Vec2, page: Page) -> DocumentTest {
    match page {
        Page::Docking => {
            let mut test = demo(size);
            open(&mut test, page);
            test
        }
        _ => alone(size, page),
    }
}

/// A bar over a phone's page, longer than it, its tools chosen or not.
fn a_bar_of_many_tools(chosen: bool) -> DocumentTest {
    use beui::dock::styled::{DockBarGrip, DockBarSurface};
    use beui::dock::{
        DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab, Docking, DockingLayout,
    };
    use beui::dock_host::styled::DockHost;
    use beui::icons::ICON_X;
    use beui::reactive::*;
    use beui::styled::Frame;
    use beui::styled::ToggleButton;

    const STAGE: u64 = 1;
    const TOOLS: usize = 16;

    let size = Vec2::new(390.0, 300.0);
    let document = build(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <Root>
                <DockHost>
                    <Docking layout focus=STAGE>
                        <DockPane id="stage">
                            <DockTab id=STAGE title="Stage">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockBar
                            id=9_u64
                            parent=STAGE
                            placement={DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center)}
                        >
                            <DockBarSurface label="Tools" @test_id="bar">||
                                <Frame @test_id="grip">
                                    <DockBarGrip />
                                </Frame>
                                <ForEach value={(0..TOOLS).collect::<Vec<_>>()}>|tool: usize|
                                    <ToggleButton
                                        icon_only=true
                                        glyph=ICON_X
                                        label={format!("Tool {tool}")}
                                        pressed={create_signal(chosen)}
                                        @test_id={format!("tool.{tool}")}
                                    />
                                </ForEach>
                            </DockBarSurface>
                        </DockBar>
                    </Docking>
                </DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, size);
    pointed_at(&mut test, size);
    test.settle();
    test
}

fn drop_bar(test: &mut DocumentTest, from: Pos2, to: Pos2) {
    use beui_host::native::testing::Target;
    test.down(Target::point(from), beui::PointerButton::Primary);
    for step in 1..=8 {
        test.hover(Target::point(from + (to - from) * (step as f32 / 8.0)));
    }
    test.pause(std::time::Duration::from_millis(200));
    test.up(Target::point(to), beui::PointerButton::Primary);
}

fn open(test: &mut DocumentTest, page: Page) {
    let row = format!("demo.catalog.{}", page.title());
    if !test.shown(&row) && test.document().find_test_id("dock.back").is_some() {
        test.click("dock.back");
    }
    for _ in 0..REVEAL_TICKS {
        let bottom = test.size().y;
        let shown = test.shown(&row) && test.rect_of(&row).bottom() <= bottom;
        if shown {
            test.click(&row);
            test.frame(Vec::new());
            // On a phone the page slides in.
            if test.document().find_test_id("dock.back").is_some() {
                settle(test);
            }
            return;
        }
        test.scroll(pos2(CATALOG_X, bottom / 2.0), Vec2::new(0.0, REVEAL_STEP));
    }
    panic!("the catalog never showed {}", page.title());
}

fn open_beside(test: &mut DocumentTest, page: Page) {
    test.frame(vec![Input::Modifiers(beui::Modifiers::CTRL)]);
    open(test, page);
    test.frame(vec![Input::Modifiers(beui::Modifiers::NONE)]);
}

fn reveal(test: &mut DocumentTest, test_id: &str) {
    let page = pos2(test.size().x * 0.75, test.size().y / 2.0);
    for _ in 0..REVEAL_TICKS {
        if test.shown(test_id) && test.rect_of(test_id).bottom() <= test.size().y {
            return;
        }
        test.scroll(page, Vec2::new(0.0, REVEAL_STEP));
    }
    panic!("the page never showed {test_id}");
}

fn touch(test: &mut DocumentTest, phase: beui::TouchPhase, pos: Pos2) {
    test.frame(vec![Input::Touch {
        id: beui::TouchId {
            device: 1,
            finger: 1,
        },
        phase,
        pos,
        force: None,
    }]);
}

fn tap_on(test: &mut DocumentTest, test_id: &str) {
    let pos = test.rect_of(test_id).center();
    touch(test, beui::TouchPhase::Start, pos);
    touch(test, beui::TouchPhase::End, pos);
    test.frame(Vec::new());
}

/// The demo's "New" menu, one of whose rows opens a page, in the sheet a finger opens it in, raised
/// to its top.
fn menu_in_a_sheet() -> DocumentTest {
    let mut test = alone(vec2(390.0, 844.0), Page::Menus);
    reveal(&mut test, "demo.new");
    tap_on(&mut test, "demo.new");
    test.settle();
    let grip = test.rect_of("sheet.handle").center();
    touch(&mut test, beui::TouchPhase::Start, grip);
    for step in 1..=10 {
        let up = vec2(0.0, -40.0 * step as f32);
        touch(&mut test, beui::TouchPhase::Move, grip + up);
    }
    touch(&mut test, beui::TouchPhase::End, grip + vec2(0.0, -400.0));
    test.settle();
    test
}

fn press_key(test: &mut DocumentTest, key: beui::Key) {
    press_key_with(test, key, beui::Modifiers::NONE);
}

fn press_key_with(test: &mut DocumentTest, key: beui::Key, modifiers: beui::Modifiers) {
    test.key(key, modifiers);
    test.frame(Vec::new());
}

fn select_line(test: &mut DocumentTest, at: Pos2) {
    test.click(at);
    test.frame(Vec::new());
    press_key(test, beui::Key::Home);
    press_key_with(test, beui::Key::End, beui::Modifiers::SHIFT);
}

fn selected_text(test: &mut DocumentTest, region: beui::NodeId) -> String {
    let state = test.document().api::<beui::styled::SelectableState>(region);
    beui::native::with_reactive_scope(test.document_mut(), || state.selected_text())
}

fn focused(test: &DocumentTest, test_id: &str) -> bool {
    let document = test.document();
    document.find_test_id(test_id).is_some()
        && document.input().focused() == document.find_test_id(test_id)
}

fn dialog_id(index: u64) -> String {
    format!("dock.dialog.{}", crate::DIALOG_TABS + index)
}

fn paint_every_page(size: Vec2, suffix: &str) {
    for page in PAGES {
        let name = format!("{}{suffix}", page.title().to_lowercase().replace(' ', "_"));
        let mut test = shown(size, page);
        test.snapshot(&name);
    }
}

fn text_x(test: &DocumentTest, text: &str) -> f32 {
    let document = test.document();
    let root = document.root().expect("the test built a root");
    find_text(document, root, text, Match::Exact)
        .and_then(|node| document.node_rect(node))
        .unwrap_or_else(|| panic!("{text} is shown"))
        .center()
        .x
}

fn menu_shows(test: &DocumentTest, text: &str) -> bool {
    let document = test.document();
    document
        .layers()
        .iter()
        .filter_map(|layer| layer.content)
        .any(|content| showing(document, content, text) > 0)
}

fn showing(document: &Document, id: NodeId, text: &str) -> usize {
    showing_within(document, id, text, false)
}

fn showing_within(document: &Document, id: NodeId, text: &str, culled: bool) -> usize {
    let laid_out = culled || document.node_rect(id).is_some();
    let here = usize::from(
        laid_out
            && document
                .arena
                .kind_of(id)
                .is_some_and(|node| document.text(node) == text),
    );
    let culled = culled || document.is_culled(id);
    here + document
        .children(id)
        .into_iter()
        .map(|child| showing_within(document, child, text, culled))
        .sum::<usize>()
}

fn lowest_edge(document: &Document, id: NodeId, clip: f32) -> f32 {
    let rect = document.node_rect(id);
    let own = rect.map_or(0.0, |rect| rect.bottom().min(clip));
    let scrolls = document
        .first_offset_within(id)
        .is_some_and(|offset| offset.id() == id);
    let clip = match rect.filter(|_| scrolls) {
        Some(rect) => rect.bottom().min(clip),
        None => clip,
    };
    document
        .children(id)
        .into_iter()
        .fold(own, |lowest, child| {
            lowest.max(lowest_edge(document, child, clip))
        })
}

fn over_the_page(size: Vec2) -> Pos2 {
    pos2(size.x * 0.7, size.y * 0.6)
}

fn tab(page: Page) -> u64 {
    Pages::tab_of(page)
        .expect("the page is open in a tab")
        .value()
}

const PHONE: Vec2 = Vec2::new(390.0, 844.0);
fn settle(test: &mut DocumentTest) {
    for _ in 0..30 {
        test.advance(Duration::from_millis(16));
        test.frame(Vec::new());
    }
}
