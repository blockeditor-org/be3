use std::collections::BTreeMap;

use crate::{HostTest, Options, Player, server};

mod a_bar_turned_upright_stands_whole_from_the_first_frame_in_another_canvas;
mod a_beui_demos_dock_joins_the_workspace_dock_as_a_locked_group;
mod a_block_added_from_the_files_is_named_in_its_row;
mod a_block_added_to_my_files_from_a_slow_server_stays_in_it;
mod a_block_dragged_onto_a_folder_in_the_files_moves_into_it;
mod a_block_dragged_out_of_the_files_goes_back_on_escape_or_once_an_app_stops;
mod a_block_hosted_with_no_editor_open_draws_no_frame_at_rest;
mod a_block_whose_app_keeps_stopping_stays_closed_until_it_is_tried_again;
mod a_canvas_exported_from_the_files_with_its_editor_closed_becomes_an_image_that_follows_it;
mod a_canvas_keeps_the_bar_its_menu_turned_off_through_a_restart_and_a_phones_menu_turns_it_on;
mod a_canvas_pans_with_the_wheel_and_drags_and_zooms_with_ctrl;
mod a_canvas_popped_out_into_a_window_hides_the_files_behind_it;
mod a_canvas_revision_previews_under_its_revision_bar;
mod a_canvas_switched_to_is_there_from_the_first_frame;
mod a_canvas_tool_bar_dragged_by_its_grip_goes_where_it_is_dropped_and_stays_there;
mod a_canvas_tool_bar_goes_where_its_grip_menu_puts_it;
mod a_canvas_tool_bar_on_a_phone_scrolls_and_goes_where_a_finger_drops_or_throws_it;
mod a_canvas_tool_bar_popped_out_lifts_out_of_its_window_and_follows_its_grip;
mod a_canvas_whose_edits_were_lost_says_so_once_in_a_wide_window;
mod a_card_dragged_from_a_canvas_to_another_goes_back_with_one_undo_in_either;
mod a_card_dragged_out_of_a_canvas_onto_a_folder_moves_its_block_there;
mod a_card_on_a_canvas_shows_its_block_and_opens_it;
mod a_carried_document_is_seen_where_it_would_land;
mod a_chat_message_sent_offline_shows_as_sending_until_the_device_reconnects;
mod a_child_placed_in_a_popover_shows_above_it;
mod a_click_into_the_second_of_two_empty_texts_types_there;
mod a_closed_blocks_tile_shows_its_thumbnail;
mod a_confirmation_in_one_editor_leaves_the_files_beside_it_live;
mod a_control_focused_in_the_desktops_apps_panel_reads_as_focused;
mod a_deleted_blocks_panel_left_alone_says_so_until_its_page_shows;
mod a_deleted_deck_says_so_once_with_a_slide_as_its_page;
mod a_deleted_joined_block_says_so_once_over_its_page;
mod a_demo_tab_unlocked_from_its_grip_moves_beneath_the_demo_with_its_page;
mod a_desktop_bar_dragged_to_another_display_stays_there_after_a_restart;
mod a_desktop_bars_panel_too_tall_for_the_display_scrolls_over_the_bars;
mod a_desktop_session_whose_app_is_not_staged_says_its_block_could_not_be_opened;
mod a_desktop_whose_gpu_is_lost_goes_on_on_a_new_one_on_each_display;
mod a_desktop_whose_lock_time_is_later_than_its_displays_locks_at_its_own;
mod a_desktop_window_moves_by_super_drag_and_keeps_its_bar_on_the_screen;
mod a_device_restarted_offline_catches_up_once_it_reconnects;
mod a_device_restarted_offline_reopens_the_document_it_had_open;
mod a_device_restarted_offline_still_lists_a_block_another_device_made;
mod a_device_restarted_offline_still_lists_a_block_it_made_offline;
mod a_device_that_cannot_reach_its_server_opens_its_files_and_edits_at_once;
mod a_device_that_loaded_my_files_adds_to_it_offline_and_the_other_sees_it_once_it_reconnects;
mod a_device_whose_accounts_do_not_read_says_so_and_starts_over_only_once_asked;
mod a_device_whose_copy_does_not_read_downloads_it_again_once_started_over;
mod a_device_whose_data_a_newer_build_made_asks_for_an_update_and_loses_none;
mod a_device_with_no_copy_and_no_server_says_so_until_it_reaches_it;
mod a_devices_first_profile_keeps_its_name_once_another_profile_and_session_are_made;
mod a_dialog_whose_app_was_ended_opens_again_as_it_is_asked_for;
mod a_docks_menu_opened_by_the_keyboard_gives_it_back_as_it_closes;
mod a_document_carried_between_two_openings_and_a_window_is_laid_out_once;
mod a_document_carried_through_every_place_of_the_dock_stays_open;
mod a_document_closed_beside_another_in_a_split_leaves_that_its_place;
mod a_document_closed_in_a_split_tab_leaves_the_files_opening;
mod a_document_of_a_session_shown_again_is_drawn_once;
mod a_document_open_in_a_tab_opens_there_in_another_editor;
mod a_document_stays_in_its_pane_until_the_one_opened_there_is_drawn;
mod a_document_whose_link_is_followed_stays_until_the_one_it_opens_is_drawn;
mod a_drag_across_an_empty_map_pans_it;
mod a_drop_an_app_never_answers_is_let_go_of_by_the_next_press;
mod a_field_tapped_in_a_program_opens_the_on_screen_keyboard;
mod a_file_chosen_once_the_picker_closed_makes_no_block_nor_does_one_of_another_kind;
mod a_file_dragged_out_of_the_panel_over_a_page_closes_it_and_is_dropped_there;
mod a_file_dropped_on_a_zoomed_canvas_lands_where_it_was_dropped;
mod a_file_flicked_to_the_edge_of_a_folders_page_opens_there_and_stays_where_it_is;
mod a_files_menu_row_keeps_its_highlight_when_the_pointer_leaves;
mod a_files_row_menu_escapes_the_files_where_drive_finds_it;
mod a_fling_paints_only_the_strip_it_uncovers;
mod a_folder_an_apps_dock_opens_over_another_goes_back_by_the_key_the_mouse_and_its_row;
mod a_folder_and_a_document_carried_out_of_the_files_open_where_they_are_dropped;
mod a_folder_is_made_renamed_and_has_its_menu_in_the_panel_over_a_page;
mod a_folder_of_blocks_an_offline_device_never_read_runs_few_editors_and_shows_them_once_online;
mod a_folder_open_in_a_tab_of_its_own_follows_its_folder;
mod a_folders_page_behind_a_document_is_there_after_each_restart;
mod a_folders_settings_lead_to_the_tags_above_and_to_a_block_a_tag_is_on;
mod a_host_panel_over_a_canvas_draws_and_takes_its_presses;
mod a_host_whose_frame_panics_ended_by_itself_at_the_next_start;
mod a_hover_in_the_add_menu_is_drawn_in_the_frame_the_pointer_moves;
mod a_joined_blocks_tabs_carry_its_menu;
mod a_joined_demos_tab_bodies_are_in_the_accessibility_tree;
mod a_key_below_a_texts_title_wakes_neither_the_files_nor_the_workspace;
mod a_keystroke_into_a_text_shows_in_its_own_frame_under_every_seed;
mod a_large_file_dropped_on_a_canvas_streams_in_steps_no_longer_than_a_small_ones;
mod a_large_file_picked_into_a_canvas_streams_in_steps_no_longer_than_a_small_ones;
mod a_link_followed_opens_in_the_tab_it_is_in_and_back_returns;
mod a_link_opened_before_the_server_is_reached_waits_for_it;
mod a_list_flung_in_an_apps_sheet_paints_only_the_strip_it_uncovers;
mod a_listing_the_server_refused_is_listed_once_it_is_tried_again;
mod a_local_account_whose_blocks_do_not_read_says_so_rather_than_opening_empty;
mod a_lock_time_chosen_in_settings_is_the_one_a_desktop_locks_at;
mod a_locked_session_leaves_nothing_to_a_root_in_space_that_goes_on_drawing_an_old_picture;
mod a_locked_session_shows_no_reports_and_marks_a_moment;
mod a_long_markdown_text_reopens_after_a_restart_at_the_line_it_showed;
mod a_long_run_replays_from_copies_of_its_guests_memories_and_none_holds_a_secret;
mod a_lost_gpu_starts_the_root_again_on_the_new_device_and_the_session_goes_on;
mod a_map_reads_its_tiles_past_a_redirect_that_stays_on_its_host_and_none_that_leaves_it;
mod a_mark_keeps_the_time_the_tap_began;
mod a_mark_waits_for_no_app_held_in_a_step;
mod a_masked_field_is_told_as_it_appears_by_the_app_and_the_root;
mod a_message_sent_in_a_chat_kept_on_the_device_shows_at_once;
mod a_moment_is_marked_by_a_tap_and_by_a_key_and_its_text_reads_from_the_saved_zip;
mod a_new_folder_is_named_in_the_files_and_opens_no_tab;
mod a_new_image_made_from_a_picked_file_lands_in_my_files;
mod a_new_image_opens_the_file_chooser_at_once_and_none_chosen_leaves_the_picker_as_it_was;
mod a_new_recovery_phrase_unlocks_another_device_and_a_third_asks_to_pair;
mod a_new_text_block_opens_in_a_tab_beside_the_files;
mod a_note_made_while_a_device_is_offline_reaches_it_once_it_reconnects;
mod a_paste_asked_for_just_before_the_window_closes_is_kept;
mod a_paste_that_lands_after_the_editor_lost_the_keyboard_reaches_no_view;
mod a_pdf_brought_in_from_a_file_shows_its_page_as_its_apps_worker_renders_it;
mod a_peer_on_another_device_sees_the_selection;
mod a_pen_drawing_on_a_canvas_has_its_app_draw_once_a_frame;
mod a_pen_draws_a_line_on_a_canvas_with_the_pen_tool;
mod a_photo_a_text_and_a_canvas_are_drawn_once_for_all_who_read_them;
mod a_picker_opening_as_a_sheet_never_blanks_what_it_opens_over;
mod a_picture_in_a_text_has_its_place_from_the_first_frame;
mod a_picture_on_a_canvas_at_rest_has_nothing_drawn;
mod a_popup_a_joined_demo_tab_places_over_its_own_window_opens_over_that_tab;
mod a_presented_slide_takes_clicks_and_leaves_the_keys_to_the_deck;
mod a_press_in_a_root_window_reaches_the_root_under_its_id_in_its_points;
mod a_press_on_the_files_add_button_closes_a_canvas_menu_and_opens_theirs;
mod a_press_outside_a_menu_and_its_submenu_closes_both_and_reaches_what_it_landed_on;
mod a_program_hears_that_the_desktop_took_a_chord_from_it;
mod a_program_locks_the_pointer_until_super_escape_takes_it_back;
mod a_program_that_inhibits_shortcuts_hears_every_chord_until_super_escape;
mod a_program_that_keeps_the_pointer_within_it_loses_it_to_super_escape;
mod a_program_that_stopped_responding_is_ended_from_its_windows_menu;
mod a_program_window_that_minimized_itself_comes_back_from_its_chip;
mod a_program_window_that_opens_or_is_switched_to_has_the_keyboard;
mod a_programs_own_title_bar_moves_and_resizes_its_window;
mod a_programs_popup_shows_and_takes_presses_past_its_window;
mod a_programs_window_menu_is_its_tabs_opened_where_it_asked;
mod a_raster_drawing_picked_in_new_is_painted_on_at_once;
mod a_recorded_window_replays_frame_by_frame_as_it_showed;
mod a_recorded_window_replays_whole_as_it_showed;
mod a_report_deleted_in_a_host_that_records_no_more_is_gone;
mod a_report_holds_a_picture_of_what_the_window_showed;
mod a_report_holds_what_the_gpu_held_of_each_app_in_its_picture;
mod a_report_replays_from_its_zip_alone_to_what_the_app_painted_at_the_mark;
mod a_reports_file_asked_for_as_the_list_closes_is_saved;
mod a_request_on_a_connection_that_silently_drops_holds_settle_until_it_is_declared_lost;
mod a_restarted_desktop_shows_the_tab_its_session_had_shown;
mod a_restarted_host_starts_the_apps_it_had_in_use_before_their_first_use;
mod a_root_opens_a_window_of_its_own_draws_into_it_and_closes_it;
mod a_root_shows_its_own_surface_with_an_apps_screen_over_it;
mod a_root_that_describes_a_tree_that_is_not_one_stops_be_host_with_it;
mod a_root_that_locks_its_session_leaves_nothing_of_it_to_a_root_in_space;
mod a_root_that_never_drew_leaves_its_report_to_see;
mod a_root_that_never_ends_a_step_marks_itself_and_the_reports_outlive_it;
mod a_root_that_stops_marks_itself_and_its_report_can_be_written_in;
mod a_run_that_ends_by_itself_in_front_is_a_report_at_the_next_start;
mod a_second_click_on_new_closes_the_picker_it_opened;
mod a_second_finger_pinches_a_canvas_only_before_the_first_drags;
mod a_second_finger_turns_a_pen_stroke_into_a_pinch;
mod a_second_session_beside_one_with_a_text_open_settles;
mod a_section_of_the_files_is_a_page_that_a_restart_keeps;
mod a_server_of_another_build_is_said_with_the_update_to_get;
mod a_server_of_another_build_keeps_nobody_from_what_is_on_the_device;
mod a_server_slow_to_answer_keeps_the_host_busy_until_it_does;
mod a_server_whose_gateway_takes_another_token_asks_for_it;
mod a_session_docked_from_its_window_keeps_the_files_behind_their_button;
mod a_session_in_the_desktop_gives_each_tab_only_its_own_blocks_actions;
mod a_settings_page_of_the_same_block_lies_over_the_list;
mod a_shape_dragged_onto_another_canvas_moves_there_and_with_ctrl_is_copied;
mod a_sheet_another_app_draws_slides_out_however_it_is_closed;
mod a_sheet_gets_where_it_goes_within_a_quarter_second_at_any_frame_rate;
mod a_sheet_rises_and_leaves_drawn_with_no_more_pipelines_than_a_start;
mod a_sheet_taking_anothers_place_dims_the_page_once;
mod a_shipped_module_changes_nothing_but_its_memory_and_does_no_relaxed_simd;
mod a_slide_is_where_it_was_panned_to_once_a_presentation_stops;
mod a_slide_picked_is_the_one_on_the_stage;
mod a_slides_canvas_bar_shares_the_top_band_with_the_presentation_toolbar;
mod a_slides_preview_catches_up_with_quick_changes_after_a_pause;
mod a_slow_save_shows_its_toast_until_it_is_dismissed_or_saved;
mod a_sound_dropped_on_a_canvas_becomes_an_audio_block;
mod a_tab_carried_as_its_app_or_the_workspace_stops_is_back_in_its_bar;
mod a_tab_carried_onto_a_further_display_floats_there;
mod a_tab_dragged_over_an_open_editor_shows_where_it_lands_above_it;
mod a_tab_dragged_over_the_panes_lays_out_only_tool_bars_until_it_is_dropped;
mod a_tab_is_named_in_its_place;
mod a_tab_keeps_its_view_through_a_resize;
mod a_tab_of_two_documents_is_back_after_a_restart;
mod a_tab_switched_to_shows_its_last_picture_until_its_app_draws_it;
mod a_tabs_menu_gives_the_keyboard_back_to_what_had_it_as_it_closes;
mod a_text_beside_the_one_with_the_caret_takes_it_though_never_clicked;
mod a_text_in_a_session_keeps_its_tabs_close_and_its_row_shows_it;
mod a_text_in_space_takes_the_words_typed_through_its_panel;
mod a_text_opening_in_a_session_never_shows_what_was_there_again;
mod a_text_reopened_after_going_back_or_a_restart_keeps_its_scroll_and_caret;
mod a_text_scrolled_just_before_a_phone_ends_the_app_in_the_background_reopens_where_it_was;
mod a_text_scrolled_just_before_another_account_is_chosen_reopens_where_it_was;
mod a_text_scrolled_just_before_the_window_closes_reopens_where_it_was;
mod a_text_shown_by_the_root_takes_ctrl_v_from_the_windows_clipboard;
mod a_text_shown_while_its_app_is_slow_takes_the_caret_once_it_catches_up;
mod a_text_that_lies_in_a_canvas_in_it_has_a_picture;
mod a_text_typed_just_before_a_phone_ends_the_app_in_the_background_is_kept;
mod a_text_typed_just_before_a_phone_ends_the_app_is_kept_though_a_paste_has_yet_to_land;
mod a_text_typed_just_before_the_window_closes_is_kept;
mod a_texts_picture_is_read_in_a_light_theme_and_a_dark_one;
mod a_tile_shows_an_edit_made_since_its_picture_was_drawn;
mod a_tool_bar_carried_over_an_open_editor_is_drawn_above_it;
mod a_tool_bar_carried_to_another_edge_turns_with_its_picture;
mod a_tool_bar_popped_out_in_one_canvas_is_popped_out_in_another_once_saved;
mod a_tooltip_from_the_files_reaches_past_them;
mod a_triangle_that_keeps_stopping_leaves_the_one_beside_it_running;
mod a_views_tile_shows_a_row_added_since_its_picture_was_drawn;
mod a_window_closed_over_the_reports_asks_about_what_is_not_saved;
mod a_window_dragged_on_the_desktop_sends_the_apps_nothing_until_it_is_let_go;
mod a_window_never_shows_the_frame_in_which_its_root_locks_the_session;
mod a_window_over_a_tab_docked_on_the_desktop_draws_above_it;
mod a_window_over_two_displays_meets_itself_at_their_edge;
mod adds_a_local_account_with_nothing_to_fill_in;
mod adds_an_account_at_a_server_typed_with_its_gateways_token;
mod adds_an_image_a_canvas_picks_through_the_root;
mod an_account_goes_on_without_its_server;
mod an_animating_editor_in_a_hidden_tab_draws_nothing_until_it_shows;
mod an_app_ended_from_running_apps_stays_closed_until_it_is_opened_again;
mod an_app_in_a_window_of_the_dock_shows_none_of_what_is_behind_it_around_a_toast;
mod an_app_is_in_front_from_its_last_input_or_since_it_shows;
mod an_app_that_never_finishes_closing_an_editor_says_its_changes_may_be_lost;
mod an_app_under_the_root_plays_sound_through_its_host;
mod an_app_with_no_editor_open_stops_once_idle_for_a_while;
mod an_app_without_beui_opens_a_page_over_its_own;
mod an_apps_bar_dragged_beside_another_opens_one_panel_at_a_time;
mod an_e_paper_tablet_types_on_the_keyboard_a_tapped_field_opens;
mod an_edit_made_offline_reads_as_kept_on_the_device_and_syncs_without_an_error;
mod an_editor_closed_while_its_menu_is_open_takes_the_menu_with_it;
mod an_editor_without_the_keyboard_that_asks_to_paste_gets_no_clipboard_read;
mod an_embeds_picture_is_drawn_at_the_size_it_shows_once_a_zoom_rests;
mod an_idle_app_stops_at_once_while_memory_is_short;
mod an_idle_text_steps_the_root_once_a_frame;
mod an_invitations_contact_link_offers_the_block_it_shares_in_its_place;
mod an_invite_that_opens_nothing_says_why_where_it_is_opened;
mod an_offline_device_refuses_to_move_a_block_into_a_folder_it_never_opened;
mod an_offline_device_says_a_block_it_never_opened_is_not_on_it_yet;
mod an_offline_device_that_never_opened_a_folder_is_told_it_cannot_add_to_it;
mod an_unused_desktop_locks_at_the_set_time;
mod asks_before_connecting_two_accounts_by_a_contact_link;
mod asks_before_leaving_a_workspace_someone_shared;
mod asks_before_opening_a_block_someone_shared_by_a_link;
mod asks_before_removing_a_local_account;
mod be_root_keeps_an_apps_instance_while_any_of_its_places_shows_it;
mod be_root_on_a_phone_hands_a_pick_from_a_blocks_menu_in_the_bar_to_its_editor;
mod be_root_runs_a_dialog_of_the_sessions_app_in_its_instance;
mod be_root_shows_a_presenting_editors_tooltip;
mod changes_a_members_role_and_removes_members_and_agents;
mod choosing_a_scale_draws_the_host_larger;
mod clicking_another_texts_tab_hands_it_the_caret;
mod clicking_away_from_the_add_picker_my_files_opened_closes_it;
mod closes_a_programs_window_from_its_tab;
mod closes_from_its_menu;
mod closing_a_demos_block_tab_closes_the_tabs_its_dock_put_in_the_workspace;
mod closing_a_presentation_while_its_notes_wait_for_the_keyboard_leaves_the_host_settled;
mod closing_counts_an_app_given_up_on_while_it_waits_for_another;
mod closing_the_window_right_after_an_edit_asks_nothing_once_it_is_saved;
mod closing_the_window_with_a_change_unsaved_and_staying_open_tells_of_saving_as_before;
mod closing_the_window_with_a_change_unsaved_asks_and_discard_exits;
mod creates_an_agent_in_a_personal_organization;
mod ctrl_f_and_escape_in_a_text_open_and_close_its_find_bar_through_the_root;
mod ctrl_shift_t_opens_the_tab_closed_last_again;
mod ctrl_tab_between_two_texts_hands_the_caret_to_the_text_shown;
mod ctrl_tab_walks_the_workspace_tabs_while_an_editor_has_the_keyboard;
mod double_clicking_a_text_in_the_files_goes_on_in_it;
mod dragging_a_splitter_lays_each_app_out_once_a_move;
mod dragging_the_workspace_splitter_draws_the_files_at_their_new_width_in_the_same_frame;
mod draws_a_host_panel_the_workspace_places;
mod draws_the_running_apps_and_block_stack_state_panels;
mod each_window_of_a_root_in_space_is_a_panel_of_its_own;
mod edits_made_offline_to_a_block_whose_access_was_lowered_are_listed_unsent_and_discarded_only_once_confirmed;
mod escape_puts_back_a_tab_carried_past_the_editor_that_has_the_keyboard;
mod files_dragged_off_a_panel_in_space_are_no_longer_over_its_window;
mod files_dropped_on_a_program_are_the_programs;
mod files_move_between_two_folders_side_by_side_by_a_drop_on_the_others_page;
mod floats_a_window_the_desktop_opens;
mod folders_of_the_files_are_pages_gone_into_and_back_from;
mod folders_open_over_one_another_are_there_after_a_restart;
mod glass_lies_under_a_menu_an_app_opens;
mod goes_to_a_file_shown_lately_or_by_its_name;
mod goes_to_a_text_by_a_word_inside_it;
mod going_to_a_file_opens_from_wherever_the_focus_is_on_the_desktop;
mod hands_a_childs_keys_to_it;
mod hands_a_programs_window_its_input;
mod hands_a_tab_clicked_the_keyboard;
mod history_opens_beside_its_document_and_a_restart_does_not_show_it;
mod holds_the_desktops_bars_and_opens_their_grips_menus;
mod in_a_narrow_pane_a_deleted_block_puts_restore_below_its_notice;
mod joins_an_organization_by_an_invite_link;
mod keep_hosting_outlives_the_editor_until_stop;
mod keeps_a_window_dragged_onto_the_bar_clear_of_it;
mod keeps_the_key_it_saw_of_a_contact_the_server_rolls_back;
mod lands_a_block_dragged_from_the_files_on_a_canvas;
mod lands_a_file_dropped_from_outside_on_a_canvas;
mod leaves_the_workspace_tabs_alone_while_its_palette_is_open;
mod lets_a_player_dig_through_the_editor_that_hosts_the_hunt;
mod lists_a_programs_window_on_the_desktop;
mod lists_a_texts_actions_in_its_palette;
mod lists_an_organizations_members_and_their_roles;
mod lists_its_organizations_again_once_they_could_not_be;
mod lists_the_desktops_window_keys_in_its_palette;
mod locks_the_screen_on_super_l;
mod makes_a_block_a_picker_creates;
mod makes_a_block_in_my_files;
mod makes_a_block_its_expanded_picker_offers;
mod moves_a_window_the_desktop_opens_by_its_grip;
mod moves_the_keyboard_between_views_with_f6;
mod moving_the_pointer_over_an_empty_part_of_the_workspace_steps_no_other_app;
mod names_an_app_that_stopped_though_it_opened_again;
mod names_an_app_that_stopped_while_a_wait_ran;
mod names_what_it_shows_to_drive;
mod new_adds_where_the_document_shown_lies;
mod no_file_of_a_devices_recording_holds_its_secrets;
mod no_file_of_a_recording_holds_a_key_an_app_keeps_in_a_block;
mod no_file_of_a_recording_holds_a_secret;
mod no_frame_of_an_ordinary_session_says_it_carries_a_secret;
mod notices_keep_clear_of_a_dialogs_buttons_and_a_chats_field;
mod notices_lie_at_the_foot_clear_of_what_is_pressed_there;
mod on_a_narrow_window_the_add_menu_from_the_files_rises_as_a_sheet;
mod on_a_phone_a_back_gesture_moves_the_text_over_a_folder_that_goes_back_too;
mod on_a_phone_a_block_put_in_a_text_is_there_after_a_back_right_away;
mod on_a_phone_a_button_on_a_texts_tool_bar_leaves_the_keyboard_open;
mod on_a_phone_a_canvas_and_its_bars_are_below_what_is_said_of_it;
mod on_a_phone_a_canvas_in_a_text_opens_from_the_toolbar;
mod on_a_phone_a_canvas_whose_edits_were_lost_says_so_over_its_page;
mod on_a_phone_a_closed_texts_picture_goes_with_its_tab;
mod on_a_phone_a_demos_dock_tabs_are_tabs_of_the_workspace;
mod on_a_phone_a_document_a_link_opens_slides_in_over_the_one_it_was_in;
mod on_a_phone_a_document_has_its_menu_once_its_content_is_there;
mod on_a_phone_a_document_slides_in_and_shows_its_body_and_tools_at_once;
mod on_a_phone_a_document_swiped_to_again_goes_back_the_way_it_came;
mod on_a_phone_a_document_swiped_to_before_it_opened_is_named_while_it_is_held;
mod on_a_phone_a_document_that_takes_long_slides_in_bare_and_then_says_that_it_loads;
mod on_a_phone_a_files_menu_rises_as_a_sheet_over_the_whole_host;
mod on_a_phone_a_finger_a_canvas_ignores_is_offered_to_turn_touch_on;
mod on_a_phone_a_new_text_opens_from_its_row_with_one_tap_after_back;
mod on_a_phone_a_notice_lies_above_a_texts_bar_and_the_keyboard;
mod on_a_phone_a_page_fades_out_beneath_the_clock;
mod on_a_phone_a_page_picked_from_the_switcher_opens_as_from_the_files;
mod on_a_phone_a_page_runs_on_to_the_screens_edges;
mod on_a_phone_a_page_that_draws_no_background_shows_none_of_the_files_as_it_slides;
mod on_a_phone_a_pages_bars_float_over_it_in_every_theme;
mod on_a_phone_a_picture_picked_from_a_file_lands_in_the_text_and_typing_goes_on_below_it;
mod on_a_phone_a_second_back_gesture_begun_on_the_page_beneath_does_not_show_it;
mod on_a_phone_a_sheet_a_menus_row_opens_in_another_app_takes_its_place;
mod on_a_phone_a_sheet_covers_the_toast_that_stood_before_it;
mod on_a_phone_a_sheet_dims_the_page_out_to_the_screens_edges;
mod on_a_phone_a_start_shows_nothing_and_then_the_whole_screen;
mod on_a_phone_a_start_that_records_shows_the_strip_with_the_first_screen;
mod on_a_phone_a_start_whose_workspace_hangs_shows_a_bar_and_later_the_menu;
mod on_a_phone_a_swipe_home_over_a_texts_tool_bar_leaves_the_text_where_it_was;
mod on_a_phone_a_swipe_on_the_title_goes_to_the_next_document_of_the_tab;
mod on_a_phone_a_tall_picture_in_a_text_stays_as_high_as_the_keyboard_comes_up;
mod on_a_phone_an_editor_stacks_over_the_files_with_its_panes_gathered_below_its_stage;
mod on_a_phone_an_opened_texts_bar_is_in_pieces_from_its_first_picture;
mod on_a_phone_back_at_the_accounts_leaves_the_app;
mod on_a_phone_back_closes_a_dialog_and_with_none_open_leaves_the_app;
mod on_a_phone_back_from_a_document_with_tabs_of_its_own_closes_it;
mod on_a_phone_back_goes_back_however_soon_after_a_block_is_put_in_a_text;
mod on_a_phone_back_leaves_each_document_opened_from_the_files;
mod on_a_phone_every_kind_of_page_runs_on_beneath_the_bar;
mod on_a_phone_find_in_a_text_opens_the_keyboard;
mod on_a_phone_glass_lies_under_the_docks_bar_and_a_texts;
mod on_a_phone_no_app_steps_as_a_page_slides_back;
mod on_a_phone_on_its_side_a_bar_is_clear_of_the_cutout_and_the_page_beneath_it;
mod on_a_phone_pages_run_on_beneath_the_bar;
mod on_a_phone_rename_is_first_in_more_and_opens_a_sheet;
mod on_a_phone_renaming_a_canvas_opens_a_sheet;
mod on_a_phone_short_swipes_that_slow_down_go_through_the_documents;
mod on_a_phone_swiping_a_canvas_tool_bar_presses_none_of_its_buttons;
mod on_a_phone_the_export_dialog_stacks_its_actions_in_its_sheet;
mod on_a_phone_the_files_and_settings_run_on_beneath_the_bar;
mod on_a_phone_the_files_are_under_whatever_the_app_opens_on;
mod on_a_phone_the_files_show_what_the_device_keeps_after_its_connection_drops;
mod on_a_phone_the_files_wait_beneath_a_text_however_long_it_is_read;
mod on_a_phone_the_format_bar_floats_above_the_keyboard;
mod on_a_phone_the_performance_panel_copies_a_report_of_the_last_frames;
mod on_a_phone_the_strip_is_above_the_floating_bar;
mod on_a_phone_the_strip_is_in_the_theme_the_person_chose;
mod on_a_phone_the_tile_of_a_block_with_nothing_in_it_shows_its_icon;
mod on_a_phone_two_fingers_that_tap_a_canvas_undo_and_three_redo;
mod on_a_phone_two_quick_backs_go_from_a_text_past_the_folder_beneath_it;
mod on_a_phone_two_quick_backs_go_from_the_menu_past_the_folder_beneath_it;
mod on_e_paper_a_card_on_a_canvas_shows_its_block;
mod on_e_paper_a_chats_message_shows_above_the_keyboard_typing_it;
mod on_e_paper_a_line_parts_the_files_from_the_editors;
mod on_e_paper_a_press_beside_a_sheet_closes_it_and_nothing_beneath_hears_it;
mod on_e_paper_a_text_scrolled_beneath_the_floating_bar_is_drawn_once;
mod on_e_paper_making_a_chat_is_drawn_once_whichever_app_hears_of_it_last;
mod on_e_paper_the_desktops_panels_and_a_programs_keys_are_drawn_once;
mod on_e_paper_the_keyboard_moving_between_texts_is_drawn_once;
mod on_e_paper_the_root_shows_white_where_its_session_shows_nothing;
mod on_e_paper_what_a_person_does_in_a_chat_and_the_files_is_drawn_once;
mod on_e_paper_what_a_person_does_on_a_canvas_is_drawn_once_and_ink_keeps_up_with_the_pen;
mod on_e_paper_what_a_person_does_with_a_text_is_drawn_once;
mod on_e_paper_work_in_a_chat_and_the_files_is_drawn_once_in_more_orders_it_lands_in;
mod on_e_paper_work_in_a_chat_and_the_files_is_drawn_once_whatever_order_it_lands_in;
mod on_e_paper_work_in_a_text_is_drawn_once_in_more_orders_it_lands_in;
mod on_e_paper_work_in_a_text_is_drawn_once_whatever_order_it_lands_in;
mod on_e_paper_work_on_a_canvas_is_drawn_once_in_more_orders_it_lands_in;
mod on_e_paper_work_on_a_canvas_is_drawn_once_whatever_order_it_lands_in;
mod one_of_a_hundred_files_of_a_name_is_found_by_its_folder_and_another_made_beside_it;
mod opening_a_document_again_takes_few_passes_of_the_root;
mod opens_a_block_its_files_open;
mod opens_a_block_whose_notification_is_pressed;
mod opens_a_joined_blocks_details_from_its_tab;
mod opens_a_link_it_is_opened_with_from_elsewhere;
mod opens_a_picker_as_a_sheet_on_a_phone;
mod opens_a_share_link_for_an_outsider_as_a_guest;
mod opens_its_palette_from_a_frame_menu;
mod opens_sessions_of_every_type_and_uses_a_profile;
mod opens_the_host_menu_under_the_account_button;
mod opens_the_share_dialog_an_editor_asks_for;
mod pages_of_the_settings_are_gone_into_and_back_from;
mod players_carry_on_with_the_next_host_once_the_first_closes_the_world;
mod presenting_a_deck_again_and_again_adds_no_blocks;
mod presenting_a_deck_fills_the_screen_until_escape;
mod pressing_another_person_in_a_text_or_a_canvas_goes_to_them;
mod pressing_the_files_after_a_text_block_moves_the_focus_to_them;
mod puts_a_contact_offer_aside_and_removes_a_contact;
mod quitting_right_after_closing_a_tab_waits_for_its_last_edits;
mod quitting_while_an_app_is_closing_an_editor_can_be_cancelled_or_not_wait;
mod recording_is_turned_on_in_the_performance_panel_and_off_at_once;
mod reopening_a_block_keeps_the_view_the_person_moved;
mod resizing_the_window_draws_the_workspace_at_the_new_size_in_the_same_frame;
mod revision_history_previews_and_restores_a_text_file;
mod rises_the_host_menu_as_a_sheet_on_a_phone;
mod settings_open_from_the_profile_menu_and_a_phone_goes_back;
mod settles_while_an_app_is_held;
mod sharing_from_a_local_account_offers_to_attach_it;
mod shows_a_picker_a_canvas_places;
mod shows_a_presentations_slides_as_previews;
mod shows_an_artifacts_settings;
mod shows_its_onboarding;
mod shows_its_own_menu_button_where_no_editor_offers_one;
mod shows_its_signed_in_block_stack;
mod shows_the_children_its_session_places;
mod shows_the_link_to_send_the_invited_person;
mod shows_the_session_picker_once_the_desktop_shell_is_killed;
mod signs_in_to_a_server_through_the_browser_and_opens_an_account;
mod stops_an_app_that_describes_a_tree_that_is_not_one;
mod super_opens_the_apps_panel_with_nothing_focused;
mod super_tab_walks_the_tabs_of_a_session_in_a_desktop_window;
mod tabs_out_of_a_host_panel_into_the_workspace;
mod takes_an_invite_link_on_its_organizations;
mod text_copied_outside_the_desktop_replaces_what_a_program_copied;
mod the_add_menu_fits_a_short_window_and_scrolls_inside_itself;
mod the_add_menu_opens_at_the_files_new;
mod the_add_menu_reaches_past_narrow_files_and_closes_on_a_press_outside;
mod the_add_menu_takes_the_pointer_over_the_splitter_beneath_it;
mod the_add_picker_settles_at_a_fractional_scale;
mod the_block_stack_crashed_after_a_while_is_spawned_again;
mod the_canvas_dock_opens_the_add_menu_at_its_block_button;
mod the_canvas_menu_ticks_its_grid_and_profile_in_submenus;
mod the_canvas_zoom_bar_floats_at_any_corner_and_stays_there;
mod the_desktop_is_one_space_across_its_displays;
mod the_desktop_shows_a_view_on_each_display_and_locks_them_all;
mod the_files_of_a_local_account_are_added_to_another;
mod the_host_shows_the_cursor_the_root_asks_of_the_window_under_the_pointer;
mod the_inspector_chord_in_the_pickers_search_inspects_the_workspace;
mod the_inspector_opens_in_the_focused_app_over_its_view_and_keeps_its_children;
mod the_on_screen_keyboard_takes_its_room_from_the_display_typed_on;
mod the_palette_lists_the_hosts_own_rows_and_switches_its_theme;
mod the_picker_hangs_on_its_tab_and_leaves_the_files_usable;
mod the_rename_card_from_the_files_reaches_past_them;
mod the_rename_card_takes_the_keyboard_with_its_name_selected;
mod the_root_asks_before_discarding_unsaved_changes_or_a_sign_in_that_ended_and_lists_invitations;
mod the_session_shows_in_the_window_itself_once_the_root_over_it_traps;
mod the_storage_page_says_what_the_server_counts;
mod the_system_stops_a_host_only_once_its_apps_took_in_their_input;
mod the_system_stops_a_host_whose_app_does_not_answer_after_a_while;
mod the_text_menu_lists_each_item_once_and_checks_line_numbers;
mod the_text_settings_point_at_the_tab_from_its_menu_and_the_palette;
mod the_workspace_killed_starts_again_from_the_session_picker_and_settles;
mod the_workspace_splitter_reaches_over_the_files_and_its_tabs_scroll_with_the_wheel;
mod the_workspace_splitter_stays_where_it_was_dragged_as_an_app_stops;
mod the_workspaces_keys_work_with_no_document_open_and_nothing_focused;
mod two_fingers_that_tap_one_of_two_texts_undo_in_that_one;
mod two_texts_side_by_side_describe_themselves_after_a_restart;
mod two_texts_together_on_a_phone_each_take_what_is_typed;
mod typing_after_a_new_session_opens_reaches_the_session;
mod typing_after_a_pause_undoes_as_its_own_step;
mod typing_after_adding_notes_reaches_the_notes;
mod typing_as_the_connection_silently_drops_leaves_the_host_settled;
mod typing_in_the_add_menu_from_the_files_reaches_it_straight_away;
mod under_the_strip_the_root_is_as_in_a_window_that_much_shorter;
mod unlinking_a_reference_in_a_text_puts_a_copy_in_its_place;
mod warns_of_a_member_no_invitation_signed_in;
mod warns_of_an_unverified_escrow_key_and_offers_a_new_recovery_phrase;
mod what_a_device_lacks_is_said_in_its_place_while_the_server_runs_another_build;
mod what_a_host_records_of_its_guests_replays_in_a_process_of_its_own;
mod what_a_keystroke_sends_across_does_not_grow_with_the_texts_length;
mod what_an_app_stops_on_as_it_opens_is_opened_no_more_after_three_times;
mod what_arrives_together_reaches_an_app_together;
mod what_editors_have_the_root_say_is_said_once_for_each_and_answered_to_the_one_that_said_it;
mod what_is_done_in_the_files_is_undone_there;
mod what_is_typed_before_a_tab_of_two_documents_is_whole_reaches_neither_them_nor_the_one_left;
mod what_lies_at_the_foot_of_a_window_is_cut_to_its_round_corners;
mod what_opens_and_closes_under_a_resting_mouse_is_hovered_as_if_it_had_moved;

/// A blue PNG of 600 × 450 pixels: wider than the phone.
const BLUE: [u8; 128] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x02, 0x58, 0x00, 0x00, 0x01, 0xc2, 0x01, 0x03, 0x00, 0x00, 0x00, 0x09, 0xbd, 0x25,
    0x27, 0x00, 0x00, 0x00, 0x03, 0x50, 0x4c, 0x54, 0x45, 0x28, 0x78, 0xdc, 0xf9, 0xa7, 0x47, 0x83,
    0x00, 0x00, 0x00, 0x38, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0xed, 0xc1, 0x31, 0x01, 0x00, 0x00,
    0x00, 0xc2, 0xa0, 0xf5, 0x4f, 0x6d, 0x0d, 0x0f, 0xa0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xbe, 0x0c, 0x85, 0x98, 0x00, 0x01,
    0x4f, 0xc3, 0x70, 0x8f, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The first of the root's notices.
const FIRST_NOTICE: &str = "#toast.9223372036854775808";

/// Where something is: its left, top, width and height.
type Place = (f32, f32, f32, f32);

/// Renames the file `from` in the files, which a notice says, with Undo.
fn rename_with_notice(host: &mut HostTest, from: &str, to: &str) {
    host.run(&["click", &format!("TreeItem \"{from}\""), "right"]);
    host.click("MenuItem \"Rename\"");
    host.wait(&format!("TextInput \"Name\" value=\"{from}\" focused"));
    host.type_text(to);
    host.key("Enter");
    host.wait(&format!("TreeItem \"{to}\""));
    host.wait("Button \"Undo\" #toast.");
    host.run(&["settle"]);
    host.pause(600);
}

fn leaves_free(one: Place, other: Place) -> bool {
    one.0 + one.2 <= other.0
        || other.0 + other.2 <= one.0
        || one.1 + one.3 <= other.1
        || other.1 + other.3 <= one.1
}

/// `notice` lies by the middle of the foot of a window `size` large, clear of `controls`.
#[track_caller]
fn lies_clear_of(host: &mut HostTest, notice: &str, size: (f32, f32), controls: &[&str]) -> Place {
    let place = host.place(notice);
    assert!(
        (place.0 + place.2 / 2.0 - size.0 / 2.0).abs() < 1.0 && place.1 > size.1 / 2.0,
        "{place:?} is by the middle of the foot"
    );
    for control in controls {
        let control = host.place(control);
        assert!(
            leaves_free(place, control),
            "{place:?} leaves {control:?} free"
        );
    }
    place
}

/// The path of a file, `Blue.png`, holding `BLUE`.
fn blue_picture() -> String {
    picture_file("Blue.png", |path| {
        std::fs::write(path, BLUE).expect("the test writes the image it picks");
    })
}

/// The path of a file called `name`, which `write` writes.
fn picture_file(name: &str, write: impl FnOnce(&std::path::Path)) -> String {
    let folder = std::env::temp_dir().join(format!("be3-embedded-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it picks");
    let file = folder.join(name);
    write(&file);
    file.to_string_lossy().into_owned()
}

/// The link the open share dialog made (`#share.links.make`), read from its field.
fn share_link(host: &mut HostTest) -> String {
    link_shown(host, "#share/")
}

/// The link of `kind` a dialog shows it made.
fn link_shown(host: &mut HostTest, kind: &str) -> String {
    host.tree()
        .lines()
        .find_map(|line| {
            let (_, value) = line.split_once("value=\"")?;
            let value = value.split('"').next()?;
            value.contains(kind).then(|| value.to_owned())
        })
        .expect("the dialog shows the link it made")
}

fn opens_the_performance_panel(host: &mut HostTest) {
    files_does(host, "host-menu");
    host.wait("#host.menu.status");
    host.click("#host.menu.panel.Performance");
    host.wait("#performance.record");
}

/// The question the root asks before it closes with changes not saved.
const DISCARD: &str = "AlertDialog \"Discard unsaved changes?\"";

/// What the root says it waits for before it closes (`quitting`).
const WAITING: &str = "AlertDialog \"Waiting for Text to finish closing\"";

/// A host whose text was typed in and its tab closed while its app is slow, and the window right
/// after, twice, with what it waits for said a moment later.
fn quitting() -> HostTest {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["type", "Kept"]);
    host.run(&["hold", "be3.text"]);
    host.click("Button \"Close tab\"");
    host.run(&["--no-settle", "close"]);
    host.run(&["--no-settle", "pause", "500"]);
    let tree = host.run(&["--no-settle", "tree"]);
    assert!(!tree.contains(WAITING), "it may be about to finish");
    host.run(&["--no-settle", "close"]);
    host.run(&["--no-settle", "pause", "700"]);
    host.wait(WAITING);
    host
}

fn add_to_my_files(host: &mut HostTest, label: &str) {
    start_adding_to_my_files(host, label);
    host.key("Enter");
    host.gone(&format!("TextInput \"Name\" value=\"{label}\""));
    host.wait(&format!("TreeItem \"{label}\""));
}

fn start_adding_to_my_files(host: &mut HostTest, label: &str) {
    open_add_to_my_files(host);
    choose_type(host, label);
    host.wait(&format!("Pane \"{label}\""));
    host.wait(&format!("TextInput \"Name\" value=\"{label}\" focused"));
}

/// How many bytes the root sent its host for its calls of `method` of `be3:root/host`.
fn asked_of_host(host: &HostTest, method: &str) -> u64 {
    let method = be_wasm_root_api::host::METHODS
        .iter()
        .find(|named| named.name.rsplit('#').next() == Some(method))
        .unwrap_or_else(|| panic!("a root's host has no method {method}"));
    host.sent()
        .into_iter()
        .filter(|((_, sent), _)| *sent == Some(method.id))
        .map(|(_, bytes)| bytes)
        .sum()
}

/// An image of 640 by 400 pixels, as a BMP file: checks of 4 pixels, which blurred would run together.
fn checks() -> Vec<u8> {
    const SIZE: (usize, usize) = (640, 400);
    const CHECK: usize = 4;
    let (width, height) = SIZE;
    let pixels = width * height * 3;
    let mut file = b"BM".to_vec();
    file.extend((54 + pixels as u32).to_le_bytes());
    file.extend([0; 4]);
    file.extend(54_u32.to_le_bytes());
    file.extend(40_u32.to_le_bytes());
    file.extend((width as u32).to_le_bytes());
    file.extend((height as u32).to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(24_u16.to_le_bytes());
    file.extend([0; 4]);
    file.extend((pixels as u32).to_le_bytes());
    file.extend([0; 16]);
    for y in 0..height {
        for x in 0..width {
            file.extend(match (x / CHECK + y / CHECK) % 2 {
                0 => [160, 30, 30],
                _ => [255, 255, 255],
            });
        }
    }
    file
}

/// Makes a triangle named `name` in My files, which opens it, and gives it the keyboard.
fn open_triangle(host: &mut HostTest, name: &str) {
    start_adding_to_my_files(host, "Triangle");
    host.key("ctrl+a");
    host.type_text(name);
    host.key("Enter");
    host.wait(&format!("TreeItem \"{name}\""));
    host.click("Image \"Triangle\"");
}

/// Starts making a folder in My files: it opens nothing, and is named in place in the files.
fn start_adding_folder_to_my_files(host: &mut HostTest) {
    open_add_to_my_files(host);
    choose_type(host, "Folder");
    host.wait("TextInput \"Name\" value=\"Folder\" focused");
}

/// Moves the clock past what was dragged gliding to where it lands.
fn glide(host: &mut HostTest) {
    host.run(&["pause", "200"]);
    host.run(&["settle"]);
    assert_eq!(host.count("#root.carried"), 0, "nothing is carried");
}

/// Drags the files' row `from` onto the row `to`, in steps, as a person drags a block onto a
/// folder to move it there.
fn drag_row(host: &mut HostTest, from: &str, to: &str) {
    let from = host.place(from);
    let to = host.place(to);
    let (x, y) = (from.0 + from.2 / 2.0, from.1 + from.3 / 2.0);
    let target = to.1 + to.3 / 2.0;
    host.run(&["down", &format!("{x},{y}")]);
    for step in 1..=4 {
        let y = y + (target - y) * step as f32 / 4.0;
        host.run(&["move", &format!("{x},{y}")]);
    }
    host.run(&["up"]);
    glide(host);
}

/// Holds the files' row `from`, dragged over the canvas `across` of its width, which shows the card
/// dropping it there would add.
fn carry_over_canvas(host: &mut HostTest, from: &str, across: f32) {
    let canvas = host.place("#infinite-canvas.canvas");
    let row = host.place(from);
    let start = (row.0 + row.2 / 2.0, row.1 + row.3 / 2.0);
    let to = (canvas.0 + canvas.2 * across, canvas.1 + canvas.3 / 2.0);
    host.run(&["down", &format!("{},{}", start.0, start.1)]);
    host.run(&["move", &format!("{},{}", start.0 + 12.0, start.1)]);
    for step in 1..=4 {
        let share = step as f32 / 4.0;
        let x = start.0 + (to.0 - start.0) * share;
        let y = start.1 + (to.1 - start.1) * share;
        host.run(&["move", &format!("{x},{y}")]);
    }
    host.wait("#infinite-canvas.arriving");
    host.wait("#root.carried");
}

/// A PNG of one red pixel.
const PNG: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The cards a canvas shows: each one's test id and where it is, as `x, y, width, height`.
fn cards(host: &mut HostTest) -> Vec<(String, [f32; 4])> {
    host.tree()
        .lines()
        .filter_map(|line| {
            let id = line.split('#').nth(1)?.split(' ').next()?;
            let card = id.starts_with("infinite-canvas.entity.");
            Some((id.to_owned(), card.then(|| place_in(line))??))
        })
        .collect()
}

/// Does `add`, a command that puts a picture on the canvas, and follows it frame by frame: the
/// picture's card has the size it keeps in the first frame that shows it.
fn adds_a_card_of_its_size(host: &mut HostTest, add: &[&str]) -> [f32; 4] {
    let before: Vec<String> = cards(host).into_iter().map(|(id, _)| id).collect();
    let added = |host: &mut HostTest| {
        let cards = cards(host).into_iter();
        let mut added = cards.filter(|(id, _)| !before.contains(id));
        let first = added.next().map(|(_, place)| place);
        assert_eq!(added.count(), 0, "the picture is one card");
        first
    };
    host.run(&["step", "on"]);
    host.run(&[&["--no-settle"], add].concat());
    let shown = (0..200).find_map(|_| {
        host.run(&["--no-settle", "state"]);
        added(host)
    });
    host.run(&["step", "off"]);
    host.run(&["settle"]);
    let settled = added(host);
    assert_eq!(shown, settled, "the card first shows as it stays");
    settled.expect("the picture lands on the canvas as a card of its own")
}

/// The window as it shows, whatever the apps laid out since (the tree says that).
struct Shot {
    width: usize,
    /// Pixels a point.
    scale: f32,
    pixels: Vec<[u8; 4]>,
}

impl Shot {
    /// Of `host`'s window, `across` points wide: under `step on`, a frame on from the last.
    fn of(host: &mut HostTest, across: f32) -> Self {
        let (width, _, rgba) = host.shot();
        let (pixels, _) = rgba.as_chunks::<4>();
        Self {
            width: width as usize,
            scale: width as f32 / across,
            pixels: pixels.to_vec(),
        }
    }

    /// The pixels of `place`, as `HostTest::place` says it.
    fn within(&self, place: (f32, f32, f32, f32)) -> impl Iterator<Item = [u8; 4]> {
        let at = |points: f32| (points.max(0.0) * self.scale).round() as usize;
        let (left, top, width, height) = place;
        let (from, to) = (at(left), at(left + width).min(self.width));
        let rows = self.pixels.chunks(self.width);
        let rows = rows.take(at(top + height)).skip(at(top));
        rows.flat_map(move |row| row[from.min(to)..to].iter().copied())
    }

    /// How many pixels of `place` text and icons draw on: far from its most common colour.
    fn ink(&self, place: (f32, f32, f32, f32)) -> usize {
        let mut counts = BTreeMap::new();
        for pixel in self.within(place) {
            *counts.entry(pixel).or_insert(0) += 1;
        }
        let Some((ground, _)) = counts.iter().max_by_key(|(_, count)| **count) else {
            return 0;
        };
        let drawn = counts
            .iter()
            .filter(|(pixel, _)| apart(**pixel, *ground) > 80);
        drawn.map(|(_, count)| *count).sum()
    }
}

/// Adds a text with a canvas in it.
fn add_a_canvas_to_a_text(host: &mut HostTest) {
    add_to_my_files(host, "Text");
    host.click("MultilineTextInput");
    host.type_text("above\n");
    host.click("#text.insert-block");
    choose_type(host, "Canvas");
    host.wait("#text.embed.0");
    host.run(&["settle"]);
}

/// The frames after a press at `at`, each drawn late (`present late`).
fn frames_after_a_press(host: &mut HostTest, at: &str) -> Vec<Shot> {
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "click", at]);
    let frames = (0..14).map(|_| Shot::of(host, 1100.0)).collect();
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    frames
}

/// How far apart two colours are, in the channel they differ most in.
fn apart(one: [u8; 4], two: [u8; 4]) -> u8 {
    let channels = one.into_iter().zip(two);
    channels
        .map(|(one, two)| one.abs_diff(two))
        .max()
        .unwrap_or(0)
}

/// Where a line of the tree says its node is, as `x, y, width, height`.
fn place_in(line: &str) -> Option<[f32; 4]> {
    let (at, size) = line.split(" at ").nth(1)?.split_once(" size ")?;
    let (x, y) = at.split_once(',')?;
    let (width, height) = size.split_whitespace().next()?.split_once('x')?;
    Some([x, y, width, height].map(|number| number.parse().unwrap_or(f32::NAN)))
}

/// The grip of the first display's own `bar` of the desktop.
fn desktop_bar_grip(host: &mut HostTest, bar: &str) -> [f32; 4] {
    let bar = format!("#desktop.bar.{bar} ");
    let tree = host.tree();
    let mut held = tree.lines().skip_while(|line| !line.contains(&bar));
    held.find(|line| line.contains("#dock.bar.") && line.contains(".grip "))
        .and_then(place_in)
        .unwrap_or_else(|| panic!("{bar} has a grip:\n{tree}"))
}

/// The middle of `place`.
fn middle([x, y, width, height]: [f32; 4]) -> (f32, f32) {
    (x + width / 2.0, y + height / 2.0)
}

fn drag_bar(host: &mut HostTest, grip: &str, to: (f32, f32)) {
    let from = host.place(grip);
    let start = (from.0 + from.2 / 2.0, from.1 + from.3 / 2.0);
    host.run(&["down", grip]);
    for step in 1..=4 {
        let share = step as f32 / 4.0;
        let x = start.0 + (to.0 - start.0) * share;
        let y = start.1 + (to.1 - start.1) * share;
        host.run(&["move", &format!("{x},{y}")]);
    }
    host.run(&["pause", "200"]);
    host.run(&["up"]);
    host.run(&["pause", "1000"]);
}

/// The one block on a canvas, which is told of by its name.
const CARD: &str = "\" #infinite-canvas.entity.";

fn add_to_canvas(host: &mut HostTest, label: &str) {
    host.click("#infinite-canvas.dock.block");
    choose_type(host, label);
    host.wait(CARD);
    host.gone("#editor.loading");
    host.run(&["settle"]);
}

/// Shows a canvas with a checklist on it, which was opened from there to add a task.
fn with_a_checklist_on_a_canvas(host: &mut HostTest) {
    add_to_my_files(host, "Canvas");
    add_to_canvas(host, "Checklist");
    host.double_click(CARD);
    host.wait("#checklist.draft");
    host.click("#checklist.draft");
    host.type_text("Buy milk");
    host.click("#checklist.add");
    host.wait("CheckBox \"Buy milk\"");
    host.click("Tab \"Canvas\"");
    host.wait(CARD);
    host.run(&["settle"]);
    host.run(&["settle"]);
}

/// Scrolls the settings list down to its organization's Policies, which a window of the tests'
/// size shows below its fold: under the root drive presses only what shows, since it cannot
/// reveal what a scroll cuts (projects/be3/guides/running/drive.md).
fn reach_policies(host: &mut HostTest) {
    host.wait("#settings.devices");
    host.run(&["scroll", "#settings.devices", "600"]);
    host.run(&["settle"]);
}

fn choose_type(host: &mut HostTest, label: &str) {
    let kind = kind_of_block(host, label);
    host.click(&kind);
    host.gone("#picker.page");
}

/// Makes a block of the kind `label`, one made of a file, of the file at `path`.
fn choose_file_type(host: &mut HostTest, label: &str, path: &str) {
    let kind = kind_of_block(host, label);
    host.run(&["upload", path, &kind]);
    host.gone("#picker.page");
}

/// The open picker's row that makes a block of the kind `label`: one of the common ones, one called what
/// is typed, or one that More kinds shows.
fn kind_of_block(host: &mut HostTest, label: &str) -> String {
    host.wait("#picker.page");
    // What it says after the name is where it makes one, or that an update loses it.
    let names = ["\"", ", "].map(|end| format!(" \"{label}{end}"));
    let row = |host: &mut HostTest| {
        let tree = host.tree();
        let mut named = tree
            .lines()
            .filter(|line| names.iter().any(|name| line.contains(name)));
        named.find_map(|line| {
            let mut words = line.split_whitespace();
            let makes = |word: &&str| {
                let made = ["new", "kind", "create"];
                let picker = word.strip_prefix("#picker.");
                let kind = picker.and_then(|row| Some(row.split_once('.')?.0));
                kind.is_some_and(|kind| made.contains(&kind))
            };
            words.find(makes).map(str::to_owned)
        })
    };
    if let Some(row) = row(host) {
        return row;
    }
    host.click("#picker.every");
    // The page slides in, on a phone's clock too.
    host.pause(600);
    host.run(&["settle"]);
    row(host).unwrap_or_else(|| panic!("the picker makes a {label}:\n{}", host.tree()))
}

/// Checks in the list a phone's title opens that every document is closed, and closes the list.
fn nothing_open(host: &mut HostTest) {
    host.click("#dock.switch");
    host.wait("Heading \"Closed\"");
    for open in ["This tab", "Other tabs"] {
        host.gone(&format!("Heading \"{open}\""));
    }
    host.run(&["back"]);
    host.pause(600);
    host.gone("#sheet.handle");
}

/// Makes First, a document of the type labelled `first`, and the text Notes, and shows them as a phone does
/// with Notes in front: it links to First, so that one followed made them two documents of one tab.
fn notes_and_first_in_a_tab_on_a_phone(host: &mut HostTest, first: &str) {
    for (name, label) in [("First", first), ("Notes", "Text")] {
        start_adding_to_my_files(host, label);
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    let url = link_of(host, "First");
    host.click("TreeItem \"Notes\"");
    host.click("#text.surface");
    host.type_text(&format!(" {url}"));
    host.synced();
    host.run(&["click", "Tab \"First\"", "right"]);
    host.click("#dock.tab.close");
    host.gone("Tab \"First\"");
    host.become_a_phone("390x844");
    host.click("Label value=\" First \"");
    host.click("#text.embed.0.open");
    host.wait("Button \"First\"");
    host.run(&["back"]);
    host.pause(600);
    host.wait("Toolbar \"Notes tools\"");
}

fn row_menu(host: &mut HostTest, title: &str) -> String {
    row_part(host, title, "more")
}

/// The link its menu's Copy puts on the clipboard for the row titled `title`.
fn link_of(host: &mut HostTest, title: &str) -> String {
    let menu = row_menu(host, title);
    host.click(&menu);
    host.click("#file-tree.more");
    host.click("#file-tree.copy");
    let copied = host.run(&["clipboard"]);
    let link = copied.split_whitespace().last();
    link.expect("a link is copied").to_owned()
}

/// Holds the row `from` of the files carried out of them, at `to`.
fn carry_to(host: &mut HostTest, from: &str, to: (f32, f32)) {
    let row = host.place(from);
    let start = middle([row.0, row.1, row.2, row.3]);
    host.run(&["down", &format!("{},{}", start.0, start.1)]);
    for step in 1..=4 {
        let share = step as f32 / 4.0;
        let x = start.0 + (to.0 - start.0) * share;
        let y = start.1 + (to.1 - start.1) * share;
        host.run(&["move", &format!("{x},{y}")]);
    }
    host.wait("#root.carried");
}

/// Adds a text called `name` in the container `into`, by its row's menu.
fn adds(host: &mut HostTest, into: &str, name: &str) {
    let menu = row_menu(host, into);
    host.click(&menu);
    host.click("#file-tree.more");
    host.click("MenuItem \"Add\"");
    choose_type(host, "Text");
    host.wait("TextInput \"Name\" value=\"Text\" focused");
    host.type_text(name);
    host.key("Enter");
    host.wait(&format!("TreeItem \"{name}\""));
}

/// The row of `title` among the files, not the one that Recent has for its tab.
fn file_row(host: &mut HostTest, title: &str) -> String {
    row_part(host, title, "row")
}

/// The `part` of the row of the files called `title`: the sidebar's where a page lists the same.
fn row_part(host: &mut HostTest, title: &str, part: &str) -> String {
    let tree = host.tree();
    let row = format!("TreeItem \"{title}\"");
    let (mut among, mut within) = (false, "");
    let parts: Vec<String> = tree
        .lines()
        .filter_map(|line| {
            if line.contains("TreeItem ") {
                among = line.contains(&row);
            }
            let mut ids = line
                .split_whitespace()
                .filter(|word| word.starts_with("#file-tree."));
            if let Some(files) = ids
                .clone()
                .find(|id| matches!(*id, "#file-tree.files" | "#file-tree.page"))
            {
                within = files;
            }
            let id = ids.find(|id| {
                among && !id.starts_with("#file-tree.recent.") && id.ends_with(&format!(".{part}"))
            })?;
            Some(format!("{within} > {id}"))
        })
        .collect();
    let sidebars = parts
        .iter()
        .find(|part| part.starts_with("#file-tree.files"));
    sidebars
        .or(parts.first())
        .unwrap_or_else(|| panic!("the file row {title:?} has no {part} in\n{tree}"))
        .clone()
}

fn open_beui_demo(host: &mut HostTest) {
    add_to_my_files(host, "beui demo");
    host.wait("Tab \"Components\"");
    host.wait("Tab \"Docking\"");
    host.gone("#editor.loading");
    host.run(&["settle"]);
}

const MORE: &str = "#dock.editors.menu";
const KEEP_HOSTING: &str = "#dock.editors.menu.child.editor.keep-hosting";
const DETAILS: &str = "#dock.editors.menu.child.editor.details";
const HISTORY: &str = "#dock.editors.menu.workspace.history";

const EDITS_LOST: &str = "Some edits to “Canvas” were lost.";

/// Has `one` draw in a new canvas, which it keeps open, and its server say edits of it were lost.
fn lose_a_canvas_edits(server: &crate::Server, one: &mut HostTest) {
    add_to_my_files(one, "Canvas");
    one.wait("#infinite-canvas.canvas");
    let (x, y, _, _) = one.place("#infinite-canvas.canvas");
    let at = |by: f32| format!("{:.0},{:.0}", x + by, y + by);
    one.click("#infinite-canvas.dock.tool.Rectangle");
    one.run(&["drag", &at(200.0), &at(300.0)]);
    one.synced();
    server.lose_edits();
}

/// Opens the settings from the profile menu, which the files' button opens.
fn open_settings(host: &mut HostTest) {
    files_does(host, "host-menu");
    host.click("#host.menu.settings");
    host.wait("#settings.display");
}

/// Has the host draw glass, which it leaves out by itself where software draws it.
fn turn_glass_on(host: &mut HostTest) {
    open_settings(host);
    host.click("#settings.display");
    host.run(&["find", "#display.glass", "reveal"]);
    host.click("#display.glass");
    host.click("ListBoxOption \"On\"");
    host.wait("Glass now applies on your devices");
}

fn open_the_desktops_settings(host: &mut HostTest) {
    host.click("#desktop.apps");
    host.click("#desktop.apps.menu");
    host.click("#host.menu.settings");
    host.wait("#settings.display");
}

/// Waits until the open counter's More menu offers Keep hosting (`hosting`), which it does only
/// while this device hosts the counter, or until it shows the menu without it.
fn hosts(host: &mut HostTest, hosting: bool) {
    host.click(MORE);
    host.wait(DETAILS);
    match hosting {
        true => host.wait(KEEP_HOSTING),
        false => host.gone(KEEP_HOSTING),
    }
    host.key("Escape");
    host.gone(DETAILS);
}

/// Asks for something new in My files, by the plus of its row in Home.
fn open_add_to_my_files(host: &mut HostTest) {
    let add = add_to_my_files_button(host);
    host.click(&add);
}

/// The plus of the row of My files in Home, or New of its page on a phone.
fn add_to_my_files_button(host: &mut HostTest) -> String {
    host.wait("#file-tree.search");
    if host.shown("#dock.switch") && host.shown("Button \"New in My files\"") {
        return "#file-tree.new".to_owned();
    }
    row_part(host, "My files", "add")
}

/// What runs `action` of the files' page on show: its button on the page, or in the bar over it. New of the
/// sidebar with no page of a container beside it is My files'.
fn files_button(host: &mut HostTest, action: &str) -> String {
    host.wait("#file-tree.search");
    let on_page = match action {
        "new-workspace" => "#file-tree.new-workspace.row".to_owned(),
        _ => format!("#file-tree.{action}"),
    };
    // Not a test id that goes on after it.
    if host.shown(&format!("{on_page} ")) {
        return on_page;
    }
    let on_dock = format!("#dock.pin.child.file-tree.{action}");
    match action {
        _ if host.shown(&on_dock) => on_dock,
        "new" => add_to_my_files_button(host),
        _ => panic!("the files do not offer {action}:\n{}", host.tree()),
    }
}

/// What has a folder's page list what it holds as tiles, and as rows.
const AS_TILES: &str = "#file-tree.display.grid";
const AS_ROWS: &str = "#file-tree.display.list";

/// Makes a folder `name` in the container whose page shows.
fn makes_a_folder(host: &mut HostTest, name: &str) {
    files_does(host, "new");
    choose_type(host, "Folder");
    // On a phone the sheet keeps the keyboard until it is out.
    host.pause(600);
    host.wait("TextInput \"Name\" value=\"Folder\" focused");
    host.type_text(name);
    host.key("Enter");
    host.wait(&format!("TreeItem \"{name}\" focused"));
    host.pause(600);
}

/// Goes from the files into the container `name`, whose page they show then.
fn goes_into(host: &mut HostTest, name: &str) {
    let row = file_row(host, name);
    host.click(&row);
    lists_what_is_in(host, name);
}

/// Makes the folder Plans in My files on a phone, whose page then shows: the button of its menu.
fn plans_on_a_phone(host: &mut HostTest) -> String {
    goes_into(host, "My files");
    makes_a_folder(host, "Plans");
    row_menu(host, "Plans")
}

/// The heading of the page of the container or section `name`.
fn title_of(name: &str) -> String {
    format!("Heading \"{name}\" #file-tree.title")
}

/// Waits until the page of the container `name` shows, and it alone but for the sidebar. A phone
/// names it in its bar.
fn lists_what_is_in(host: &mut HostTest, name: &str) {
    host.wait("#file-tree.page");
    host.pause(600);
    match host.shown("#dock.switch") {
        true => host.wait(&format!("Button \"{name}\" #dock.switch")),
        false => host.wait(&title_of(name)),
    }
    let pages = host.count("GenericContainer #file-tree.page at ");
    assert_eq!(pages, 1, "the page of {name} shows alone");
}

/// Types `text` as the name of the row `title` of the files, a field of theirs that stays open.
fn types_a_name_in_the_files(host: &mut HostTest, title: &str, text: &str) {
    let menu = row_menu(host, title);
    host.click(&menu);
    host.click("MenuItem \"Rename");
    host.wait(&format!("TextInput \"Name\" value=\"{title}\" focused"));
    host.type_text(text);
}

/// Goes from the folder's page that shows to the one `name` of its path.
fn goes_up_to(host: &mut HostTest, name: &str) {
    host.click(&format!("Button \"Open {name}\""));
}

/// Back from a page of the files, which a phone shows over another.
const FOLDER: &str = "#dock.back";

fn files_does(host: &mut HostTest, action: &str) {
    let button = files_button(host, action);
    host.click(&button);
}

fn pan_zoom_world(host: &mut HostTest) -> (f32, f32, f32, f32) {
    let origin = host.place("#pan_zoom.card.0");
    let right = host.place("#pan_zoom.card.5");
    let scale = (right.0 + right.2 - origin.0) / 820.0;
    (origin.0, origin.1, 880.0 * scale, 580.0 * scale)
}

/// The toast that says the server runs another build (be-root's `OTHER_BUILD_TOAST`).
const OTHER_BUILD_TOAST: &str = "#toast.18446744073709551613";

/// Makes an organization named `name` from be-host's own host menu, which opens it.
fn create_organization(host: &mut HostTest, name: &str) {
    files_does(host, "host-menu");
    host.click("#host.menu.switch-organization");
    host.click("TextInput \"Organization name\"");
    host.type_text(name);
    host.click("Button \"Create\"");
    host.wait("#file-tree.search");
}

/// Makes a contact link from the host menu's Contacts, and closes them: the link they showed.
fn make_contact_link(host: &mut HostTest) -> String {
    files_does(host, "host-menu");
    host.click("#host.menu.contacts");
    host.click("#host.contacts.new-link");
    host.wait("#host.contacts.link");
    let link = link_shown(host, "#contact/");
    host.key("Escape");
    host.pause(500);
    host.gone("Dialog \"Contacts\"");
    link
}

/// Opens `link` from the host menu's Contacts, up to the question of whether to connect.
fn open_contact_link(host: &mut HostTest, link: &str) {
    files_does(host, "host-menu");
    host.click("#host.menu.contacts");
    host.click("#host.contacts.paste");
    host.type_text(link);
    host.click("#host.contacts.open");
    host.wait("#host.contacts.offer");
}

/// Opens the add menu with the pointer over one of its rows, stops the clock with `step on`
/// (each command then runs one frame) and moves the pointer onto another row in one frame.
/// Answers what `state` said after that frame.
fn hover_another_add_menu_row_in_one_frame(host: &mut HostTest) -> String {
    open_add_to_my_files(host);
    host.wait("#picker.page");
    host.run(&["settle"]);
    let middle = |(x, y, width, height): (f32, f32, f32, f32)| {
        format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0)
    };
    let from = middle(host.place("Button \"Folder\""));
    host.run(&["move", &from]);
    let to = middle(host.place("#picker.new.import"));
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "move", &to]);
    host.run(&["state"])
}

/// How many colors the left and the right half of the window show.
fn colors_of_halves(host: &mut HostTest) -> [usize; 2] {
    let (width, _, rgba) = host.shot();
    let width = width as usize;
    [0..width / 2, width / 2..width].map(|half| {
        let rows = rgba.chunks_exact(width * 4);
        rows.flat_map(|row| row[half.start * 4..half.end * 4].chunks_exact(4))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    })
}

/// The count drive's `frames` gives for `name` (`window`, or a program's own line).
fn counted(frames: &str, name: &str) -> u64 {
    frames
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{name}: ")))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("drive counts {name}'s frames:\n{frames}"))
}

/// The frames the program ran for `act`, the passes of the root in them, until it settled, and how
/// many frames after its input the last change of what shows came, with
/// the clock stopped. Under `step on` each frame runs only once what the last asked of the apps
/// and the block store is done. Drive runs one frame of its own for `frames`, which is not the
/// act's: under `step on` one the act left asked for runs as that and is not counted.
fn frames_until_settled(
    host: &mut HostTest,
    act: impl FnOnce(&mut HostTest) -> String,
) -> (u32, u32, u32) {
    const DRIVES_OWN: u32 = 1;
    host.run(&["frames"]);
    act(host);
    let frames = host.run(&["frames"]);
    let counted = |name: &str| -> u32 {
        frames
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|rest| rest.split(' ').next())
            .and_then(|count| count.parse().ok())
            .unwrap_or_else(|| panic!("drive counts {name}:\n{frames}"))
    };
    (
        counted("window: ").saturating_sub(DRIVES_OWN),
        counted("root passes: ").saturating_sub(DRIVES_OWN),
        counted("input: what shows changed at most "),
    )
}

fn tap(host: &mut HostTest, target: &str) {
    host.run(&["tap", target]);
}

/// The e-paper tablet in process, under the schedule of `seed`, or else the test's own. What a
/// schedule holds back lands within its frame: an app that answers a frame late is drawn late.
fn epaper(seed: Option<u64>) -> HostTest {
    let mut host = HostTest::start(Options {
        gpu: true,
        epaper: true,
        seed,
        ..Options::default()
    });
    host.run(&["holds", "within-frame"]);
    host
}

/// Does `work` on the e-paper tablet under each of `seeds`, whose schedule steps the apps and hands
/// on what they send in an order of its own.
fn on_e_paper_in_the_orders_of(seeds: std::ops::RangeInclusive<u64>, work: fn(&mut HostTest)) {
    for seed in seeds {
        eprintln!("seed {seed}");
        let mut host = epaper(Some(seed));
        work(&mut host);
        host.close();
    }
}

/// What a person does with a text and the panes around it, each settling at once on an e-paper
/// panel.
fn work_in_a_text(host: &mut HostTest) {
    let add = add_to_my_files_button(host);
    host.settles_at_once("the block picker opening", |host| tap(host, &add));
    let text = kind_of_block(host, "Text");
    host.settles_at_once("a text made", |host| tap(host, &text));
    host.wait("TextInput \"Name\" value=\"Text\" focused");
    host.key("Enter");
    host.wait("TreeItem \"Text\"");
    host.settles_at_once("a tap into the text", |host| tap(host, "#text.surface"));
    host.settles_at_once("a key typed", |host| host.type_text("N"));
    let long: String = (1..=80).map(|n| format!("\nLine {n}")).collect();
    host.run(&["clipboard", &long]);
    host.settles_at_once("a long text pasted", |host| host.key("ctrl+v"));
    host.settles_at_once("a swipe over the text", |host| {
        host.run(&["swipe", "700,900", "700,400"]);
    });
    host.settles_at_once("the wheel over the text", |host| {
        host.run(&["wheel", "#text.surface", "3"]);
    });
    // The wheel's scroll bar goes, which shows beside the menu's sheet.
    host.pause(1000);
    host.settles_at_once("the text's menu opening", |host| tap(host, MORE));
    // The menu closed the keyboard, which moved the text: its scroll bar shows for a while.
    host.pause(1000);
    host.settles_at_once("the text's menu closing", |host| host.key("Escape"));
    host.settles_at_once("the text closing", |host| {
        tap(host, "Button \"Close tab\"");
    });
    host.settles_at_once("the text opening", |host| {
        tap(host, "#file-tree.files > TreeItem \"N\"")
    });
}

/// The row of the revision the open history calls the current one, and how it reads once a later one
/// is saved.
fn current_revision(host: &mut HostTest) -> (String, String) {
    host.wait("Current");
    let tree = host.tree();
    let lines: Vec<&str> = tree.lines().map(str::trim).collect();
    let row = lines
        .windows(2)
        .find(|row| row[0].contains("#workspace.revision.") && row[1].contains("Current"))
        .expect("what is open has a saved revision");
    let id = row[0]
        .split_whitespace()
        .find(|word| word.starts_with('#'))
        .expect("its row is named");
    let (named, _) = row[1]
        .split_once(" description")
        .expect("it is the current one");
    (id.to_owned(), format!("{named} at"))
}

/// What a person does with a chat and in the files pane, each settling at once on an e-paper
/// panel.
fn work_in_a_chat_and_the_files(host: &mut HostTest) {
    open_add_to_my_files(host);
    host.wait("#picker.page");
    host.settles_at_once("its name typed", |host| host.type_text("Chat"));
    let chat = kind_of_block(host, "Chat");
    // What was typed is its name, so none is asked for.
    host.settles_at_once("a chat made", |host| tap(host, &chat));
    host.wait("TreeItem \"Chat\"");
    host.settles_at_once("a tap into the message", |host| tap(host, "#chat.draft"));
    host.settles_at_once("the message typed", |host| host.type_text("Hello"));
    host.settles_at_once("the message sent", |host| tap(host, "#chat.send"));
    let more = row_menu(host, "Chat");
    host.settles_at_once("the row's menu opening", |host| tap(host, &more));
    host.settles_at_once("the row's name edited", |host| {
        tap(host, "MenuItem \"Rename");
    });
    host.settles_at_once("the name typed", |host| host.type_text("Talk"));
    host.settles_at_once("the row renamed", |host| host.key("Enter"));
    host.settles_at_once("the session's menu opening", |host| {
        tap(host, "#file-tree.host-menu");
    });
    host.settles_at_once("the session's menu closing", |host| host.key("Escape"));
    host.settles_at_once("the search opening", |host| host.key("ctrl+k"));
    host.settles_at_once("the search closing", |host| host.key("Escape"));
    tap(host, "Button \"Close tab\"");
    host.settles_at_once("the chat opening", |host| {
        tap(host, "#file-tree.files > TreeItem \"Talk\"")
    });
    // By a finger as the rest: a mouse left there has the button say its name.
    let add = add_to_my_files_button(host);
    tap(host, &add);
    let chat = kind_of_block(host, "Chat");
    host.settles_at_once("another chat made", |host| tap(host, &chat));
}

/// What a person does with a pen and their fingers on a canvas, each settling at once on an
/// e-paper panel, with the ink of each pen sample in the frame that delivers it.
fn work_on_a_canvas(host: &mut HostTest) {
    open_add_to_my_files(host);
    let canvas = kind_of_block(host, "Canvas");
    host.settles_at_once("a canvas made", |host| tap(host, &canvas));
    host.key("Enter");
    host.wait("TreeItem \"Canvas\"");
    tap(host, "Button \"Close tab\"");
    host.settles_at_once("the canvas opening", |host| {
        tap(host, "#file-tree.files > TreeItem \"Canvas\"")
    });
    let (x, y, width, height) = host.place("#infinite-canvas.canvas");
    let at = |across: f32, down: f32| format!("{:.0},{:.0}", x + width * across, y + height * down);
    let tool = |name: &str| format!("#infinite-canvas.dock.tool.{name}");
    host.settles_at_once("the pen taken", |host| tap(host, &tool("Pen")));
    host.settles_at_once("a stroke", |host| {
        host.run(&["pen", "move", &at(0.3, 0.3)]);
        host.run(&["pen", "move", &at(0.5, 0.35)]);
        host.run(&["pen", "draw", &at(0.2, 0.4), &at(0.7, 0.5), "12"]);
        host.run(&["pen", "leave"]);
    });
    host.settles_at_once("the eraser taken", |host| tap(host, &tool("Eraser")));
    host.settles_at_once("the stroke erased", |host| {
        host.run(&["pen", "draw", &at(0.4, 0.3), &at(0.45, 0.6), "8"]);
        host.run(&["pen", "leave"]);
    });
    host.settles_at_once("a pinch", |host| {
        host.run(&["pinch", &at(0.5, 0.5), "2"]);
    });
    host.settles_at_once("the block picker opening", |host| {
        tap(host, "#infinite-canvas.dock.block");
    });
    host.settles_at_once("the block picker closing", |host| host.key("Escape"));
}

/// The apps stepped since this was last asked: one steps for all it is sent. The stack is none of
/// them: it lays out and draws nothing, and writes what a press changed within seconds of it.
fn stepped(host: &mut HostTest) -> Vec<String> {
    let frames = host.run(&["frames"]);
    let apps = frames.lines().filter_map(|line| line.split_once(": "));
    apps.map(|(app, _)| app.to_owned())
        .filter(|app| app.starts_with("be3.") && app != "be3.stack")
        .collect()
}

/// The ways to one more account, from the accounts the files' menu manages.
fn ways_to_an_account(host: &mut HostTest) {
    files_does(host, "host-menu");
    host.click("#host.menu.accounts");
    host.click("#account.add");
    host.wait("#welcome.device");
}

/// The recovery words `tree` shows, six to a column, each after its number.
fn recovery_words(tree: &str) -> Vec<String> {
    let columns = tree.lines().filter_map(|line| {
        let (_, value) = line.split_once("value=\"")?;
        let value = value.split('"').next()?;
        (value.starts_with("1. ") || value.starts_with("7. ")).then(|| value.replace("\\n", " "))
    });
    let words = columns.collect::<Vec<_>>().join(" ");
    let words = words.split_whitespace();
    words
        .filter(|word| !word.ends_with('.'))
        .map(str::to_owned)
        .collect()
}
