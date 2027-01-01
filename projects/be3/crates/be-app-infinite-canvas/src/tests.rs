use be_sdk_beui::testing::Host;
use std::collections::{BTreeMap, HashSet};

use be_sdk_beui::be_block::{
    DisplaySettings, Settings, SettingsContent, SettingsProfile, SettingsProfileContent,
};
use be_sdk_beui::be_block_content::BlockContent as _;
use be_sdk_beui::be_block_content::Root;
use be_sdk_beui::be_block_content::presence::PresenceKind;
use be_sdk_beui::beui::canvas::{Camera, PanZoomView};
use be_sdk_beui::beui::native::{Pictured, Shape};
use be_sdk_beui::beui::reactive::Get;
use be_sdk_beui::beui::{Pos2, Rect, Vec2};
use be_sdk_beui::{BlockInfo, BlockParent, ChildPreview, PreviewImage};
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_database::database::{CellValue, DatabaseValue};
use be_type_image::ImageContent;
use be_type_infinite_canvas::Canvas;
use be_type_infinite_canvas::{
    CanvasArrowhead, CanvasColor, CanvasComponent, CanvasEntity, CanvasFill, CanvasLook,
    CanvasPoint, CanvasProfile, CanvasSample, CanvasShape, CanvasStrokeStyle, CanvasTextSize,
    CanvasTransform, InfiniteCanvasOperation,
};
use be_type_infinite_canvas::{CanvasPixel, CanvasPixelUpdate, CanvasRaster};
use uuid::Uuid;

use crate::geometry::entity_bounds;
use crate::root::CanvasRoot;
use crate::root::state::{
    attach_component, clear_damaged_value, remove_component, set_component_value,
};
use be_sdk_beui::beui::{PenPhase, PointerButton};
use be_type_infinite_canvas::CanvasContent;

mod a_block_a_few_pixels_wide_is_shown_as_its_card;
mod a_block_of_which_there_is_no_picture_is_a_box_with_its_name;
mod a_block_picker_opened_at_a_point_of_the_canvas_moves_with_it;
mod a_canvas_a_finger_pans_runs_on_as_it_is_let_go_of;
mod a_canvas_copy_names_its_blocks_only_in_refs;
mod a_canvas_paste_refuses_refs_that_do_not_match_its_blocks;
mod a_card_dragged_out_of_a_canvas_is_its_block_elsewhere;
mod a_card_dragged_over_a_bar_in_a_window_of_its_own_stays_under_the_pointer;
mod a_card_dropped_into_a_frame_or_out_of_it_keeps_its_picture;
mod a_card_held_over_a_bar_at_the_canvass_edge_scrolls_the_world_under_it;
mod a_card_is_selected_as_any_thing_and_opens_its_block;
mod a_card_on_the_canvas_points_its_dialogs_at_itself;
mod a_card_shows_its_picture_as_deep_as_a_document_goes;
mod a_cards_menu_opens_and_renames_its_block;
mod a_caret_stays_where_it_is_as_its_text_is_let_out_of_its_frame;
mod a_carried_shape_shows_here_and_to_a_peer_and_is_written_once_dropped;
mod a_childs_first_size_after_another_write_is_a_step_of_its_own;
mod a_chosen_tool_is_kept_as_the_profile_changes;
mod a_colour_put_into_the_palette_and_taken_out_shows_so;
mod a_copied_arrow_is_bound_to_the_copies_made_with_it;
mod a_copy_of_a_card_still_waiting_for_its_size_gets_it_too;
mod a_copy_of_a_copy_pasted_over_the_original_goes_beside_both;
mod a_corner_dragged_past_the_diagonal_never_makes_the_shape_it_keeps_jump;
mod a_damaged_color_of_a_shape_is_chosen_again;
mod a_deleted_group_someone_put_more_in_stays_and_says_so;
mod a_dock_too_wide_for_the_canvas_scrolls_to_its_last_tools;
mod a_drag_in_a_label_being_edited_selects_it_and_leaves_the_shape_in_place;
mod a_drag_in_text_being_edited_selects_it_and_leaves_the_text_in_place;
mod a_drag_never_walks_the_canvas;
mod a_drag_that_selects_or_moves_keeps_its_finger_and_a_pan_or_a_stroke_does_not;
mod a_drag_with_space_held_pans_wherever_the_keyboard_is;
mod a_drawing_tool_returns_to_select_unless_the_tool_is_locked;
mod a_drop_past_the_depth_of_a_document_stays_out_and_a_paste_lands_on_the_canvas;
mod a_dropped_block_moves_is_referenced_or_copied_as_the_modifiers_pick;
mod a_dropped_card_takes_its_childs_size_in_the_step_that_added_it;
mod a_dropped_file_lands_at_the_world_point_under_the_drop;
mod a_dropped_slide_takes_its_own_size_rather_than_the_cards;
mod a_duplicating_move_writes_its_copies_as_it_goes;
mod a_file_lands_where_it_is_dropped_not_where_it_was_last_dragged_over;
mod a_finger_drags_a_transform_field_in_the_unfolded_inspector;
mod a_finger_drops_a_shape_into_a_frame_but_not_a_locked_one;
mod a_finger_held_on_a_handle_resizes_from_there;
mod a_finger_held_on_a_layer_carries_it_into_a_frame;
mod a_finger_held_still_drags_a_box_from_there;
mod a_finger_just_outside_a_corner_resizes_the_selection;
mod a_finger_lost_as_it_pans_leaves_the_canvas_there;
mod a_finger_on_the_pen_tool_draws_before_it_moves;
mod a_finger_pans_a_canvas_that_is_only_read_from_on_what_is_in_it;
mod a_finger_pans_from_a_locked_thing_inside_the_selections_box;
mod a_finger_with_the_cursor_moves_what_can_be_moved_and_else_the_canvas;
mod a_frame_background_is_picked_in_the_sidebar;
mod a_frame_being_drawn_lies_right_below_what_is_wholly_within_it;
mod a_frame_covers_what_is_listed_below_it;
mod a_frame_drawn_around_the_first_one_becomes_the_first;
mod a_frame_exports_what_it_holds_clipped_to_it;
mod a_frame_holds_what_is_drawn_or_dropped_on_it_and_takes_it_along;
mod a_frame_pasted_again_lands_beside_its_copies_not_in_them;
mod a_frame_ungrouped_lets_out_what_it_holds_and_deleted_takes_it_along;
mod a_frames_name_grows_with_the_persons_text_and_is_pressed_where_it_shows;
mod a_group_cut_leaves_what_is_locked_in_it_with_its_block;
mod a_group_dragged_to_another_canvas_is_a_group_there_and_gone_here;
mod a_group_goes_as_one_and_takes_along_what_it_holds;
mod a_group_in_a_group_is_entered_and_left_a_level_at_a_time;
mod a_group_with_a_frame_in_it_is_resized_and_moved_with_each_thing_once;
mod a_growing_stroke_writes_only_its_new_points;
mod a_hand_drawn_shape_is_the_same_for_the_same_seed;
mod a_hand_drawn_shape_stays_within_its_reach;
mod a_held_finger_opens_no_menu_in_any_tool;
mod a_held_resize_relays_one_small_message_a_frame;
mod a_hovering_pen_draws_nothing_with_any_tool;
mod a_kind_of_group_a_newer_version_has_is_a_box_around_what_it_holds;
mod a_layer_carried_up_the_panel_parts_the_layers_it_passes;
mod a_layer_dragged_into_a_frame_or_out_of_it_stays_where_it_shows;
mod a_layer_dropped_on_its_own_edge_moves_nothing;
mod a_letter_typed_into_a_field_picks_no_tool;
mod a_line_is_bound_while_it_is_drawn_onto_a_shape;
mod a_line_resized_along_itself_gets_no_thicker;
mod a_locked_layer_is_not_carried_in_the_panel_nor_anything_into_one;
mod a_locked_member_stays_as_its_group_goes_to_another_canvas;
mod a_long_stroke_being_drawn_shows_no_seams_between_its_pieces;
mod a_long_text_is_as_high_in_an_svg_as_its_lines_are;
mod a_member_that_cant_be_brought_along_stays_in_its_group;
mod a_mouse_or_a_pen_with_the_cursor_moves_a_thing_and_boxes_the_empty_canvas;
mod a_moved_entity_is_drawn_where_it_was_dropped;
mod a_multiple_selection_outlines_each_selected_entity;
mod a_new_frame_takes_in_what_lies_wholly_within_it;
mod a_new_shape_takes_the_last_style_used;
mod a_new_text_box_is_written_with_its_first_keystroke;
mod a_new_text_box_left_empty_at_close_leaves_nothing;
mod a_painted_scaled_raster_layer_duplicates_with_its_pixels_and_scale;
mod a_pan_called_off_by_escape_does_not_run_on;
mod a_paste_goes_into_the_frame_selected_and_a_frames_copy_beside_it;
mod a_paste_goes_where_its_menu_was_opened;
mod a_peer_draws_a_bound_line_following_each_frame_of_a_held_resize;
mod a_peer_sees_a_shape_while_it_is_dragged;
mod a_peer_sees_a_stroke_while_it_is_drawn;
mod a_peer_sees_where_another_is_writing;
mod a_peer_types_into_the_text_being_edited;
mod a_pen_draws_until_a_tool_is_chosen;
mod a_pen_lift_catalogues_only_the_new_stroke;
mod a_pen_move_paints_and_visits_no_entity_again;
mod a_pen_selects_in_a_canvas_that_is_only_read;
mod a_phone_canvas_keeps_its_tools_in_a_dock_and_zoom_pill;
mod a_phone_canvas_unfolds_its_inspector_from_the_selection_bar;
mod a_picture_dropped_or_pasted_has_its_size_as_its_card_is_made;
mod a_picture_of_a_block_and_its_page_fade_as_one;
mod a_picture_of_a_block_is_resized_freely_and_a_double_click_on_a_handle_fits_it;
mod a_picture_of_a_block_lies_exactly_in_its_card;
mod a_picture_of_a_block_lies_in_the_order_of_its_card;
mod a_png_export_draws_formatted_text_as_the_canvas_does;
mod a_png_exported_to_the_workspace_follows_the_canvas;
mod a_press_called_off_leaves_what_was_selected;
mod a_press_picks_what_lies_over_a_shown_card;
mod a_preview_with_no_camera_fits_its_frame;
mod a_preview_with_no_frame_shows_the_whole_of_a_thick_outline;
mod a_raster_layer_copied_into_another_canvas_keeps_its_pixels_and_scale;
mod a_raster_layer_is_drawn_pixel_sharp_with_its_grid;
mod a_raster_layer_is_exported_pixel_sharp;
mod a_raster_layer_scaled_by_its_handles_draws_its_pixels_larger;
mod a_raster_stroke_is_one_undo_step_and_escape_calls_it_off;
mod a_resize_handle_follows_the_drag_rather_than_jumping_to_the_pointer;
mod a_scrubbed_number_previews_and_is_written_once_released;
mod a_second_finger_calls_off_the_shape_being_drawn;
mod a_selected_bound_arrow_shows_where_each_end_is_anchored;
mod a_selection_around_the_view_pans_by_a_finger_beside_what_is_selected;
mod a_selection_carried_from_the_keyboard_steps_and_drops_as_one_edit;
mod a_selection_is_copied_and_exported_as_png;
mod a_setting_is_kept_beside_settings_gone_for_good_and_refused_beside_ones_that_may_open;
mod a_shape_carried_into_the_edge_band_scrolls_the_world_under_it;
mod a_shape_dragged_from_another_canvas_leaves_it_unless_copied;
mod a_shape_dragged_out_of_view_is_still_the_one_dragged;
mod a_shape_is_drawn_while_dragged_as_it_lands;
mod a_short_finger_stroke_keeps_every_point;
mod a_sidebar_drag_whose_control_goes_lets_go_of_its_hold;
mod a_size_told_after_an_add_is_undone_and_redone_adds_no_step;
mod a_stand_in_is_drawn_until_a_shape_is_built;
mod a_stroke_drawn_in_pieces_has_the_outline_of_the_whole_stroke;
mod a_stroke_ends_where_it_was_seen_though_its_frame_is_deleted;
mod a_template_makes_an_empty_canvas_ready_for_what_one_makes;
mod a_text_area_keeps_its_box_when_entered_and_typed_into;
mod a_text_box_and_a_stroke_begun_on_a_frame_are_in_it;
mod a_text_box_begun_goes_along_with_its_frame;
mod a_text_box_begun_in_an_empty_frame_shows_where_it_was_pressed;
mod a_text_label_draws_its_lists_and_quotes;
mod a_text_moved_turned_or_recoloured_keeps_its_lines;
mod a_text_nobody_writes_in_is_painted_as_its_text_area_draws_it;
mod a_text_tapped_in_starts_at_the_tap;
mod a_text_with_no_words_is_called_text_in_the_layers;
mod a_tools_badge_follows_a_hovering_mouse_and_not_a_pen;
mod a_turned_text_area_is_cut_off_at_its_box;
mod a_typed_transform_value_is_one_edit;
mod a_view_moved_to_stays_as_the_window_is_resized;
mod a_zoom_out_over_a_few_shapes_and_back_builds_nothing_again;
mod all_of_the_context_menu_is_in_the_frames_menu_too;
mod an_arrow_drawn_between_two_shapes_follows_them_when_they_move;
mod an_artifact_made_again_writes_only_its_content_until_it_is_unlinked;
mod an_entity_of_a_newer_version_is_a_box_that_says_so_and_can_only_be_deleted;
mod an_entity_with_a_value_of_a_newer_version_is_never_copied_short;
mod an_export_draws_in_the_theme_the_host_shows;
mod an_export_fits_an_image_whole_into_its_box_and_names_any_other_block;
mod an_export_marks_the_list_markers_and_quote_bars_it_cannot_draw;
mod an_export_shows_frames_backgrounds_in_their_place;
mod an_image_still_loading_is_drawn_as_its_thumbhash;
mod an_image_that_could_not_be_read_is_reported_to_the_host;
mod an_old_canvas_looks_as_it_did;
mod an_svg_cuts_a_text_too_long_for_its_box_off_as_a_png_does;
mod an_undo_mid_move_puts_it_back_and_lets_go_of_the_drag;
mod at_full_size_a_raster_pixel_is_one_screen_point;
mod attaching_component_fills_only_missing_selected_entities;
mod box_and_lasso_select_drag_around_things_by_every_pointer;
mod choosing_a_pixel_tool_marks_it_in_the_dock;
mod clearing_a_damaged_component_value_leaves_the_others_theirs;
mod clearing_a_raster_layer_needs_the_dialog;
mod clicking_an_entity_selects_it_and_shows_its_handles;
mod closing_the_canvas_right_after_a_drop_keeps_the_card;
mod copying_as_svg_writes_every_shape_kind;
mod double_clicking_a_group_enters_it;
mod double_clicking_the_empty_canvas_writes_text_there;
mod dragging_a_frame_wakes_nothing_it_holds;
mod dragging_a_transform_field_twice_keeps_the_first_drag;
mod dragging_an_end_of_a_selected_line_moves_only_that_end;
mod dragging_any_transform_field_moves_the_entity;
mod dragging_one_entity_wakes_only_that_entity;
mod dragging_the_eraser_dims_what_it_crosses_and_erases_it_on_release;
mod dragging_the_middle_of_a_line_bends_it_at_a_new_point;
mod dragging_the_opacity_slider_previews_and_is_written_once_released;
mod dragging_with_the_frame_tool_adds_a_frame;
mod dragging_with_the_rectangle_tool_adds_a_rectangle;
mod drawing_on_the_canvas_paints_a_raster_layer;
mod drawing_with_a_finger_adds_a_rectangle;
mod enter_on_a_selected_shape_edits_its_label;
mod escape_mid_resize_puts_the_size_back_and_writes_nothing;
mod escape_puts_a_move_back_and_writes_nothing;
mod every_frame_of_a_drag_draws_a_bound_end_on_the_moved_shape;
mod every_shape_is_drawn_in_the_clean_look;
mod every_shape_is_drawn_in_the_hand_drawn_look;
mod every_transform_field_previews_what_is_typed;
mod fill_and_the_eyedropper_work_on_the_layer_under_the_pointer;
mod fit_all_holds_when_the_window_resizes;
mod fit_all_on_an_empty_canvas_returns_to_the_default_view;
mod fit_all_without_frames_zooms_to_everything;
mod fit_all_zooms_to_the_first_frame;
mod frames_hide_the_grid_outside_them_and_keep_a_hairline_outline;
mod freehand_is_drawn_as_an_outline_that_follows_pressure;
mod handwriting_is_drawn_as_it_was_written_however_small;
mod ignoring_touch_before_the_settings_were_read_is_kept_once_they_are;
mod layers_dropped_leave_out_one_deleted_meanwhile;
mod leaving_a_text_shows_what_was_written_from_the_first_frame;
mod once_a_pen_has_drawn_a_finger_in_the_pen_tool_selects;
mod one_undo_takes_back_a_whole_gesture;
mod opening_and_selecting_build_nothing_for_what_is_out_of_view;
mod panning_and_zooming_paints_no_entity_again;
mod panning_paints_no_frame_backdrop_again;
mod panning_paints_no_grid_dot_again;
mod panning_paints_no_selection_handle_again;
mod pasted_canvas_items_show_the_blocks_their_refs_name;
mod pasting_blocks_places_those_the_host_allows_as_editors;
mod pasting_puts_the_objects_under_the_pointer;
mod pasting_several_blocks_is_one_undo_step_with_their_fits;
mod pen_strokes_are_smooth_curves_at_any_zoom;
mod pressing_another_person_brings_them_into_view;
mod removing_component_deletes_its_values_from_all_selected_entities;
mod resizing_a_raster_layer_opens_a_card_on_its_button;
mod rotating_with_the_handle_is_drawn;
mod selections_are_shared_with_peers_and_theirs_are_drawn;
mod setting_component_value_writes_the_same_value_to_all_selected_entities;
mod shapes_that_were_deleted_hold_nothing_up_and_keep_no_signals;
mod simulated_pressure_is_the_same_at_any_sample_rate;
mod snapping_to_whole_pixels_is_on_in_raster_and_off_elsewhere;
mod switching_the_profile_changes_this_viewers_chrome_and_the_default;
mod switching_to_vector_draws_the_next_shape_clean;
mod tabbing_through_the_dock_shows_each_focus_ring_whole;
mod tapping_a_text_after_its_neighbour_does_not_open_it;
mod tapping_selected_text_on_a_phone_edits_it;
mod text_is_edited_where_it_is_drawn;
mod text_left_empty_leaves_nothing_behind;
mod text_shrinks_with_a_zoom_out_before_it_is_shaped_again;
mod text_sits_against_the_edges_it_is_aligned_to;
mod text_tapped_in_where_the_keyboard_opens_keeps_the_keyboard;
mod text_written_near_the_bottom_stays_in_view_when_the_keyboard_opens;
mod the_actions_menu_deletes_the_selection;
mod the_arrow_keys_and_a_group_keep_a_thing_in_what_holds_it;
mod the_canvas_paints_the_entities_it_holds;
mod the_dock_ends_with_ignore_touch_after_the_block_button;
mod the_ellipse_and_diamond_tools_draw_their_shapes;
mod the_eraser_end_of_a_pen_deletes_what_it_touches;
mod the_eraser_finds_shapes_where_they_have_moved_to;
mod the_eraser_writes_one_removal_and_none_of_its_dimming;
mod the_frame_a_drop_goes_into_is_outlined;
mod the_grid_is_a_setting_of_the_canvas_drawn_behind_it;
mod the_inspector_arranges_and_sets_what_is_selected;
mod the_intrinsic_size_follows_the_first_frame;
mod the_lasso_selects_only_what_it_encloses;
mod the_layers_panel_folds_what_a_thing_holds_and_shows_the_selected_one_there;
mod the_layers_panel_selects_reorders_and_hides;
mod the_letters_and_numbers_pick_every_tool;
mod the_mode_dock_switches_the_profile;
mod the_palette_and_the_shortcuts_run_the_canvas_actions;
mod the_pen_barrel_button_opens_the_context_menu;
mod the_pen_tool_asks_for_every_sample_before_its_stroke_begins;
mod the_pen_tool_draws_a_stylus_stroke_as_wide_as_it_is_pressed;
mod the_pen_tool_keeps_every_coalesced_sample_and_draws_the_predicted_tail;
mod the_pencil_asks_for_every_sample_before_its_stroke_begins;
mod the_pixel_rectangle_previews_and_lands_as_it_is_dragged;
mod the_preview_fills_the_frame_with_its_background;
mod the_preview_shows_the_first_frame;
mod the_selection_bar_fits_a_phone_whatever_is_selected;
mod the_style_popover_fits_a_phone_above_the_dock;
mod the_style_popover_restyles_the_selection;
mod the_text_tool_drafts_its_box_while_it_is_dragged;
mod the_tool_bar_docked_along_the_bottom_takes_room_from_the_stage;
mod the_tool_bar_moved_to_the_left_stands_its_tools_in_a_column;
mod the_tool_bar_pops_out_of_the_canvas_into_a_window;
mod the_transform_fields_edit_the_selected_entity;
mod turned_text_is_drawn_turned_as_it_is_exported;
mod turning_touch_off_in_the_dock_keeps_fingers_off_the_canvas;
mod typed_text_grows_away_from_the_edges_it_is_aligned_to;
mod typing_a_transform_value_and_pressing_escape_edits_nothing;
mod what_a_frame_covers_is_not_written_in_painted_on_nor_bound_to;
mod what_a_frame_holds_comes_into_view_as_the_frame_is_dragged;
mod what_a_frame_holds_is_drawn_where_it_is_between_points;
mod what_a_peer_reorders_updates_the_order_buttons;
mod what_a_zoom_brings_into_view_is_built_over_several_frames;
mod what_covers_the_view_is_a_surface_to_a_finger_until_it_is_selected;
mod what_hangs_over_a_frames_edge_stays_in_it_as_long_as_it_touches_it;
mod what_hangs_over_its_frames_edge_can_be_dropped_into_another_frame;
mod what_is_being_drawn_is_built_at_once_on_a_crowded_board;
mod what_is_folded_away_in_the_layers_panel_stays_selected;
mod what_is_tiny_or_more_than_can_be_built_is_drawn_without_nodes;
mod what_lies_beside_a_frames_name_is_picked;
mod with_binding_off_or_ctrl_held_a_line_drawn_onto_a_shape_stays_free;
mod without_motion_a_zoom_builds_in_one_frame_when_it_rests;
mod zoomed_text_wraps_the_same_while_edited_and_takes_typing_where_pressed;

fn colored(red: u8, green: u8, blue: u8) -> CanvasColor {
    CanvasColor::Rgba {
        red,
        green,
        blue,
        alpha: 255,
    }
}

fn placed(id: u128, shape: CanvasShape, center: CanvasPoint) -> CanvasEntity {
    let mut entity = shaped(Uuid::from_u128(id), shape);
    entity.set_transform(CanvasTransform::new(
        center,
        CanvasPoint::new(120.0, 80.0),
        0.0,
    ));
    entity
}

/// A filled rectangle, which a press in its middle hits.
fn slab(id: u128, center: CanvasPoint) -> CanvasEntity {
    let mut slab = placed(id, CanvasShape::Rectangle, center);
    slab.style.fill = CanvasFill::Solid;
    slab
}

fn every_shape(look: CanvasLook) -> Vec<CanvasEntity> {
    let mut ellipse = placed(1, CanvasShape::Ellipse, CanvasPoint::new(-160.0, -100.0));
    ellipse.style.fill = CanvasFill::Solid;
    ellipse.style.fill_color = colored(250, 200, 80);
    let mut diamond = placed(2, CanvasShape::Diamond, CanvasPoint::new(0.0, -100.0));
    diamond.style.stroke_style = CanvasStrokeStyle::Dashed;
    diamond.style.stroke_color = colored(25, 113, 194);
    let mut labelled = placed(3, CanvasShape::Rectangle, CanvasPoint::new(160.0, -100.0));
    labelled.text = "Label".into();
    labelled.style.text_size = CanvasTextSize::Small;

    let mut polyline = path(
        Uuid::from_u128(4),
        &[
            CanvasPoint::new(-220.0, 20.0),
            CanvasPoint::new(-140.0, 80.0),
            CanvasPoint::new(-60.0, 20.0),
        ],
    );
    polyline.style.start_arrowhead = CanvasArrowhead::Arrow;
    polyline.style.end_arrowhead = CanvasArrowhead::Arrow;
    polyline.style.stroke_style = CanvasStrokeStyle::Dotted;

    let mut curve = path(
        Uuid::from_u128(5),
        &[CanvasPoint::new(0.0, 20.0), CanvasPoint::new(0.0, 100.0)],
    );
    let mut points = curve.points().to_vec();
    points[0].handle_out = Some(CanvasPoint::new(80.0, 0.0));
    points[1].handle_in = Some(CanvasPoint::new(-80.0, 0.0));
    curve.set_points(points);
    curve.text = "curve".into();
    curve.style.text_size = CanvasTextSize::Small;

    let freehand = stroke(
        Uuid::from_u128(6),
        &[
            CanvasPoint::new(120.0, 30.0),
            CanvasPoint::new(160.0, 70.0),
            CanvasPoint::new(200.0, 40.0),
        ],
        vec![0.2, 0.9, 0.5],
    );

    let mut hatched = placed(7, CanvasShape::Rectangle, CanvasPoint::new(-160.0, 160.0));
    hatched.style.fill = CanvasFill::Hatched;
    hatched.style.fill_color = colored(224, 49, 49);
    hatched.style.corner_radius = 16.0;
    let mut crossed = placed(8, CanvasShape::Ellipse, CanvasPoint::new(0.0, 160.0));
    crossed.style.fill = CanvasFill::Hatched;
    crossed.style.fill_color = colored(47, 158, 68);
    crossed.turn_to(0.3);
    let mut solid = placed(9, CanvasShape::Diamond, CanvasPoint::new(160.0, 160.0));
    solid.style.fill = CanvasFill::Solid;
    solid.style.fill_color = colored(25, 113, 194);
    solid.style.stroke_width = 4.0;

    let mut every = vec![
        ellipse, diamond, labelled, polyline, curve, freehand, hatched, crossed, solid,
    ];
    for entity in &mut every {
        entity.style.look = look;
    }
    every
}

fn shaped(id: Uuid, shape: CanvasShape) -> CanvasEntity {
    let mut entity = CanvasEntity::new(
        shape,
        CanvasTransform::new(CanvasPoint::default(), CanvasPoint::new(10.0, 10.0), 0.0),
    );
    entity.id = id;
    entity.style.seed = id.as_u128() as u32;
    entity
}

fn entity(id: Uuid) -> CanvasEntity {
    shaped(id, CanvasShape::Rectangle)
}

fn path(id: Uuid, world: &[CanvasPoint]) -> CanvasEntity {
    let mut path = CanvasEntity::path(world).with_id(id);
    path.style.seed = id.as_u128() as u32;
    path
}

fn stroke(id: Uuid, world: &[CanvasPoint], pressures: Vec<f32>) -> CanvasEntity {
    let samples: Vec<CanvasSample> = (world.iter().zip(pressures))
        .map(|(at, pressure)| CanvasSample::new(*at, pressure))
        .collect();
    let mut stroke = CanvasEntity::pen(&samples, 1.0).with_id(id);
    stroke.style.seed = id.as_u128() as u32;
    stroke
}

fn frame(id: u128, center: CanvasPoint, size: CanvasPoint) -> CanvasEntity {
    let mut frame = shaped(Uuid::from_u128(id), CanvasShape::Frame);
    frame.set_transform(CanvasTransform::new(center, size, 0.0));
    frame.text = format!("Frame {id}").as_str().into();
    frame
}

/// Where the canvas, at its own size, shows a point of its own, told by `shown`, one of its shapes.
fn on_screen(
    editor: &BeuiTest<CanvasRoot>,
    shown: &CanvasEntity,
) -> impl Fn(f32, f32) -> be_sdk_beui::beui::Pos2 + use<> {
    let there = editor.rect_of(&format!("infinite-canvas.entity.{}", shown.id));
    let center = shown.transform().center;
    move |x, y| there.center() + Vec2::new(x - center.x, y - center.y)
}

/// Where the layers panel shows the row of `id`.
fn layer(editor: &BeuiTest<CanvasRoot>, id: Uuid) -> be_sdk_beui::beui::Rect {
    editor.rect_of(&format!("infinite-canvas.layer.{id}.row"))
}

/// Answers for each block placed with a picture of it.
fn show_pictures(editor: &mut BeuiTest<CanvasRoot>) {
    editor.report_children(|_, status| {
        status.preview = ChildPreview::Image(PreviewImage {
            image: 1,
            width: 320,
            height: 240,
        });
    });
    editor.run();
}

/// Where the last frame drew a picture of a block.
fn pictures(editor: &BeuiTest<CanvasRoot>) -> Vec<be_sdk_beui::beui::Rect> {
    let drawn = editor.drawn().expect("the canvas has drawn");
    let shapes = drawn.shapes().into_iter();
    let pictures = shapes.filter_map(|shape| match shape {
        Shape::Image {
            rect,
            image: Pictured::Texture(_),
            ..
        } => Some(rect),
        _ => None,
    });
    pictures.collect()
}

/// The holder of each of `ids`.
fn holders<const N: usize>(editor: &BeuiTest<CanvasRoot>, ids: [Uuid; N]) -> [Option<Uuid>; N] {
    let all = entities(editor);
    let held = |id| {
        all.iter()
            .find(|held| held.id == id)
            .map(CanvasEntity::holder)
    };
    ids.map(|id| held(id).expect("it is on the canvas"))
}

/// A group for the entities whose holder it is named.
fn group() -> CanvasEntity {
    let transform = CanvasTransform::new(CanvasPoint::default(), CanvasPoint::default(), 0.0);
    CanvasEntity::new(CanvasShape::Group, transform)
}

fn card() -> CanvasEntity {
    let mut card = entity(Uuid::from_u128(1));
    card.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(180.0, 120.0),
        0.0,
    ));
    card.style.fill = CanvasFill::Solid;
    card.style.fill_color = CanvasColor::Rgba {
        red: 60,
        green: 110,
        blue: 90,
        alpha: 255,
    };
    card
}

fn open(canvas: &Canvas, preview: bool, known: &[BlockInfo]) -> BeuiTest<CanvasRoot> {
    open_sized(canvas, preview, known, None)
}

fn open_sized(
    canvas: &Canvas,
    preview: bool,
    known: &[BlockInfo],
    size: Option<Vec2>,
) -> BeuiTest<CanvasRoot> {
    let block = Uuid::new_v4();
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(
        <CanvasContent as be_sdk_beui::be_block_content::BlockContent>::CONTENT_TYPE,
    );
    let editor = be_sdk_beui::testing::open(&host, block);
    let test = match preview {
        true => BeuiTest::preview(editor),
        false => BeuiTest::new(editor),
    };
    let test = match size {
        Some(size) => test.with_size(size).on_phone(),
        None => test,
    };
    let mut harness = test;
    for info in known {
        harness.store().add_block(info.clone());
    }
    harness.hold(None, CanvasContent::new(canvas));
    harness.store().keep_history::<CanvasContent>(None);
    harness.run();
    harness
}

fn camera(editor: &BeuiTest<CanvasRoot>) -> Camera {
    let document = editor.document();
    let stage = document.find_test_id("infinite-canvas.stage");
    document.api::<Camera>(stage.expect("the canvas has a stage"))
}

/// Has the canvas's origin show at `middle` of the window, at `scale`.
fn look(editor: &mut BeuiTest<CanvasRoot>, middle: Pos2, scale: f32) {
    let stage = editor.rect_of("infinite-canvas.canvas");
    let center = Pos2::ZERO + (stage.center() - middle) / scale;
    camera(editor).keep(Some(PanZoomView::new(center, scale)));
}

/// Zooms the canvas by `factor`, what shows at `at` of the window staying there.
fn zoom_at(editor: &mut BeuiTest<CanvasRoot>, at: Pos2, factor: f32) {
    let camera = camera(editor);
    let view = camera.view().get_untracked();
    let view = view.expect("the canvas has a camera");
    let stage = editor.rect_of("infinite-canvas.canvas");
    let origin = stage.min + view.origin.to_vec2();
    look(editor, at + (origin - at) * factor, view.scale * factor);
    editor.run();
}

/// What of the canvas shows clear of the bars over it.
fn clear(editor: &BeuiTest<CanvasRoot>) -> Rect {
    let (camera, stage) = (camera(editor), editor.rect_of("infinite-canvas.canvas"));
    let view = camera
        .view()
        .get_untracked()
        .expect("the canvas has a camera");
    let clear = view.rect_to_screen(camera.clear().get_untracked());
    clear.translate(stage.min.to_vec2())
}

fn editor(entities: &[CanvasEntity]) -> BeuiTest<CanvasRoot> {
    open(&Canvas::with_entities(entities.to_vec()), false, &[])
}

fn phone(entities: &[CanvasEntity]) -> BeuiTest<CanvasRoot> {
    open_sized(
        &Canvas::with_entities(entities.to_vec()),
        false,
        &[],
        Some(Vec2::new(390.0, 760.0)),
    )
}

fn display_settings_here(editor: &mut BeuiTest<CanvasRoot>) -> Uuid {
    let settings = settings_listed(editor);
    hold_settings(editor, settings)
}

/// Lists the account's settings, which hold nothing yet: they have yet to be read.
fn settings_listed(editor: &mut BeuiTest<CanvasRoot>) -> Uuid {
    let settings = Uuid::new_v4();
    editor.store().add_block(BlockInfo::new(
        settings,
        Settings::CONTENT_TYPE,
        BlockParent::Root,
    ));
    editor.run();
    settings
}

/// Has the account's `settings` read, with display settings for the device.
fn hold_settings(editor: &mut BeuiTest<CanvasRoot>, settings: Uuid) -> Uuid {
    let client = editor.host().client_id();
    let (profile, display) = (Uuid::new_v4(), Uuid::new_v4());
    let store = editor.store();
    store.add_block(BlockInfo::new(
        profile,
        SettingsProfile::CONTENT_TYPE,
        BlockParent::Block(settings),
    ));
    store.add_block(BlockInfo::new(
        display,
        DisplaySettings::CONTENT_TYPE,
        BlockParent::Block(profile),
    ));
    let mut held = SettingsContent::default();
    held.apply(&Settings::add_profile(client, profile));
    store.hold(Some(settings), held);
    let mut own = SettingsProfileContent::default();
    own.apply(&SettingsProfile::set_kind(
        DisplaySettings::CONTENT_TYPE,
        display,
    ));
    store.hold(Some(profile), own);
    store.hold(
        Some(display),
        be_sdk_beui::be_block::DisplaySettingsContent::default(),
    );
    editor.run();
    display
}

fn vector(entities: impl IntoIterator<Item = CanvasEntity>) -> Canvas {
    let mut canvas = Canvas::with_entities(entities);
    canvas.profile = CanvasProfile::Vector;
    canvas
}

fn vector_editor(entities: &[CanvasEntity]) -> BeuiTest<CanvasRoot> {
    open(&vector(entities.to_vec()), false, &[])
}

/// Where a finger's drag by `by` from `from` leaves the entity `id`, less where it was, once it has
/// rested so that nothing runs on. A canvas the finger pans follows but for `TOUCH_DRAG_THRESHOLD`.
fn finger_drags(editor: &mut BeuiTest<CanvasRoot>, from: Pos2, by: Vec2, id: Uuid) -> Vec2 {
    use be_sdk_beui::beui::TouchPhase;
    let id = format!("infinite-canvas.entity.{id}");
    let was = editor.rect_of(&id).min;
    editor.fingers(TouchPhase::Start, &[(1, from)]);
    editor.fingers(TouchPhase::Move, &[(1, from + by * 0.5)]);
    editor.fingers(TouchPhase::Move, &[(1, from + by)]);
    editor.advance(std::time::Duration::from_millis(300));
    editor.run();
    editor.fingers(TouchPhase::End, &[(1, from + by)]);
    editor.settle();
    editor.rect_of(&id).min - was
}

fn vector_phone(entities: &[CanvasEntity]) -> BeuiTest<CanvasRoot> {
    open_sized(
        &vector(entities.to_vec()),
        false,
        &[],
        Some(Vec2::new(390.0, 760.0)),
    )
}

fn apply(editor: &mut BeuiTest<CanvasRoot>, operation: InfiniteCanvasOperation) {
    let edit = Canvas::edit_in(&editor.content::<CanvasContent>(None), &operation);
    editor.edit::<CanvasContent>(None, &edit);
}

fn entities(editor: &BeuiTest<CanvasRoot>) -> Vec<CanvasEntity> {
    Canvas::entities(&editor.content::<CanvasContent>(None))
}

/// The test id of the text field being edited, written or drafted.
fn edited_text(editor: &BeuiTest<CanvasRoot>) -> Option<String> {
    let document = editor.document();
    document
        .focus_ancestry()
        .iter()
        .flat_map(|node| document.node_test_ids(*node).to_vec())
        .find(|id| id.starts_with("infinite-canvas.text."))
}

/// What is written on the canvas, with where, in what colour and how it is turned.
fn drawn_words(editor: &BeuiTest<CanvasRoot>) -> Vec<String> {
    let output = editor.drawn().expect("the canvas has drawn");
    let mut shapes = Vec::new();
    for layer in output.layers.iter() {
        layer.flatten(&mut shapes);
    }
    let mut words: Vec<String> = shapes
        .into_iter()
        .filter_map(|shape| match shape {
            be_sdk_beui::beui::native::Shape::Text {
                origin,
                galley,
                color,
                rotation,
                clip,
                ..
            } => {
                let shown =
                    be_sdk_beui::beui::Rect::from_min_size(origin, galley.size()).intersect(clip);
                let words = galley
                    .text()
                    .contains(|letter: char| letter.is_ascii_alphabetic());
                (words && shown.is_positive()).then(|| {
                    format!(
                        "{:?} at {:.2} {:.2} in {color:?} turned {:.2}",
                        galley.text().trim(),
                        origin.x,
                        origin.y,
                        rotation.angle
                    )
                })
            }
            _ => None,
        })
        .collect();
    words.sort();
    words
}

fn forward_presence(
    from: &mut BeuiTest<CanvasRoot>,
    to: &mut BeuiTest<CanvasRoot>,
    held: &mut BTreeMap<Uuid, Vec<u8>>,
) {
    for shown in from.take_shown_presence() {
        match shown.value {
            Some(value) => held.insert(shown.kind, value),
            None => held.remove(&shown.kind),
        };
    }
    to.set_peers(
        None,
        held.iter()
            .map(|(kind, value)| be_sdk_beui::PeerPresence {
                client: 7,
                seat: 7,
                kind: *kind,
                value: value.clone(),
            })
            .collect(),
    );
    to.run();
}

/// The clients two editors' stores name each other by in one session (`join_session`), and
/// the origins their submissions go under at the other.
const FIRST_PEER: u64 = 7;
const SECOND_PEER: u64 = 8;
const PEER_ORIGINS: u64 = 0x7000;

/// Joins the two editors' devices into one session, as two devices' replicas share a block's
/// session: what each holds tentatively is previewed by the other (`relay_session`).
fn join_session(first: &mut BeuiTest<CanvasRoot>, second: &mut BeuiTest<CanvasRoot>) {
    first.store().join_peer(None, SECOND_PEER);
    second.store().join_peer(None, FIRST_PEER);
    relay_session(first, second, FIRST_PEER);
    relay_session(second, first, SECOND_PEER);
}

/// Hands `to` what `from`, which `to` names `client`, sent its session since the last call:
/// its relayed messages and its submissions. Answers how many edits it submitted.
fn relay_session(
    from: &mut BeuiTest<CanvasRoot>,
    to: &mut BeuiTest<CanvasRoot>,
    client: u64,
) -> usize {
    let relayed = from.store().take_relayed(None);
    let submitted = relayed
        .iter()
        .filter(|relayed| matches!(relayed, be_sdk_test::Relayed::Submission { .. }))
        .count();
    to.store()
        .receive_relayed(None, client, PEER_ORIGINS + client, relayed);
    to.step(Vec::new());
    submitted
}

fn undo(editor: &mut BeuiTest<CanvasRoot>) {
    let block = editor.block_id().expect("the canvas has a block");
    editor.editor().undo(block);
    editor.run();
}

fn sync(from: &mut BeuiTest<CanvasRoot>, to: &mut BeuiTest<CanvasRoot>) {
    for operation in from.store().take_written(None) {
        to.store().apply_elsewhere(None, operation);
    }
    to.run();
}

const RASTER_ZOOM: f32 = 8.0;

fn raster_canvas(entities: &[CanvasEntity]) -> Canvas {
    let mut content = CanvasContent::new(&Canvas {
        profile: CanvasProfile::Raster,
        ..Canvas::with_entities([])
    });
    for entity in entities {
        let edit = Canvas::edit_in(
            &content,
            &InfiniteCanvasOperation::Add {
                entity: Box::new(entity.clone()),
                pixels: None,
            },
        );
        content.apply(&edit);
    }
    content.root()
}

fn raster_editor(entities: &[CanvasEntity]) -> BeuiTest<CanvasRoot> {
    let mut editor = open(&raster_canvas(entities), false, &[]);
    let center = editor.rect_of("infinite-canvas.canvas").center();
    look(&mut editor, center, RASTER_ZOOM);
    editor.run();
    // One with nothing painted on it opens with the pencil.
    editor.click("infinite-canvas.dock.tool.Cursor");
    editor
}

fn raster_layer(id: u128, center: CanvasPoint, side: u16) -> CanvasEntity {
    let mut layer = CanvasEntity::raster(center, side, side);
    layer.id = Uuid::from_u128(id);
    layer
}

fn raster_of(editor: &BeuiTest<CanvasRoot>, id: Uuid) -> CanvasRaster {
    Canvas::raster(&editor.content::<CanvasContent>(None), id).expect("the layer holds pixels")
}

fn painted(raster: &CanvasRaster) -> usize {
    raster
        .rgba_bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] != 0)
        .count()
}

fn paint(editor: &mut BeuiTest<CanvasRoot>, id: Uuid, pixels: &[(u16, u16)], color: CanvasPixel) {
    apply(
        editor,
        InfiniteCanvasOperation::Paint {
            id,
            pixels: pixels
                .iter()
                .map(|&(x, y)| CanvasPixelUpdate { x, y, color })
                .collect(),
        },
    );
    editor.run();
}

fn painted_scaled_layer() -> (BeuiTest<CanvasRoot>, Uuid) {
    let layer = raster_layer(1, CanvasPoint::default(), 8);
    let mut editor = raster_editor(std::slice::from_ref(&layer));
    paint(&mut editor, layer.id, &[(1, 1), (6, 2), (3, 6)], RED);
    let mut scaled = rasters(&editor).remove(0);
    scaled.set_size(CanvasPoint::new(16.0, 16.0));
    apply(
        &mut editor,
        InfiniteCanvasOperation::Update {
            entities: vec![scaled],
        },
    );
    editor.run();
    let center = editor.rect_of("infinite-canvas.canvas").center();
    editor.click(center + Vec2::new(4.0, 4.0));
    (editor, layer.id)
}

fn rasters(editor: &BeuiTest<CanvasRoot>) -> Vec<CanvasEntity> {
    entities(editor)
        .into_iter()
        .filter(|entity| entity.shape == CanvasShape::Raster)
        .collect()
}

/// What ends each test id shown that begins with `start`, in the order they are laid out in.
fn shown_under(editor: &BeuiTest<CanvasRoot>, start: &str) -> Vec<String> {
    let ids = editor.test_ids();
    let mut shown: Vec<(Rect, &str)> = ids
        .iter()
        .filter_map(|(id, at)| Some((at[0].rect, id.strip_prefix(start)?)))
        .collect();
    shown.sort_by(|(a, _), (b, _)| {
        a.top()
            .total_cmp(&b.top())
            .then(a.left().total_cmp(&b.left()))
    });
    shown.into_iter().map(|(_, id)| id.to_owned()).collect()
}

fn pressed(editor: &BeuiTest<CanvasRoot>, test_id: &str) -> bool {
    use be_sdk_beui::beui::styled::ToggleApi;
    let node = editor
        .document()
        .find_test_id(test_id)
        .unwrap_or_else(|| panic!("nothing has the test id {test_id}"));
    editor.document().api::<ToggleApi>(node).checked().get()
}

const RED: CanvasPixel = CanvasPixel::new(220, 40, 40, 255);
const BLACK: CanvasPixel = CanvasPixel::new(0, 0, 0, 255);

/// The Export dialog of the canvas `editor` shows, run as its exporter `name`: the editor's
/// `editor.export.<name>` asks the host for it, and the host runs it in the canvas's app, here
/// a test of its own that holds the canvas as it is now, and the blocks it embeds.
fn export_dialog(editor: &mut BeuiTest<CanvasRoot>, name: &str) -> BeuiTest<CanvasRoot> {
    editor.app_catalog();
    editor.run_action(&format!("editor.export.{name}"));
    let asked = editor.take_export_requests();
    let [(block, request)] = asked.as_slice() else {
        panic!("exporting asks the host for one Export dialog, asked {asked:?}");
    };
    let host = Host::default();
    host.set_editable(true);
    let mut dialog = BeuiTest::export(
        host,
        be_sdk_beui::OpenExport {
            block_id: *block,
            block_type:
                <CanvasContent as be_sdk_beui::be_block_content::BlockContent>::CONTENT_TYPE,
            request: request.clone(),
        },
    )
    .with_size(Vec2::new(520.0, 260.0));
    hold_canvas(editor, &mut dialog, *block);
    dialog.run();
    dialog
}

/// Holds in `test` the canvas `block` that `editor` shows, as it is now, with what the graph
/// says of the blocks it embeds: as the host holds it for an instance that reads it.
fn hold_canvas(editor: &BeuiTest<CanvasRoot>, test: &mut BeuiTest<CanvasRoot>, block: Uuid) {
    test.store().register(be_type_image::registrations());
    test.store().register(be_type_workspace::registrations());
    for entity in entities(editor) {
        if let Some(info) = entity
            .block
            .and_then(|embedded| editor.store().block(embedded))
        {
            if info.block_type == ImageContent::CONTENT_TYPE {
                test.hold(Some(info.id), editor.content::<ImageContent>(Some(info.id)));
            }
            test.store().add_block(info);
        }
    }
    test.store().add_block(BlockInfo::new(
        block,
        <CanvasContent as be_sdk_beui::be_block_content::BlockContent>::CONTENT_TYPE,
        BlockParent::Root,
    ));
    test.hold(Some(block), editor.content::<CanvasContent>(None));
}

/// What the canvas `editor` shows copies as, exported by its exporter `name` with the settings
/// the open canvas starts from (what is selected): the file the Export dialog's Copy puts on
/// the clipboard, in `format`.
fn copied_export(editor: &mut BeuiTest<CanvasRoot>, name: &str, format: &str) -> Vec<u8> {
    let mut dialog = export_dialog(editor, name);
    dialog.click("export.copy");
    dialog.run();
    let copied = dialog.take_copied(format);
    let [item] = copied.as_slice() else {
        panic!(
            "Copy puts one {format} on the clipboard, put {}; failed with {:?}",
            copied.len(),
            dialog.take_reported_failures()
        );
    };
    item.data.clone()
}
