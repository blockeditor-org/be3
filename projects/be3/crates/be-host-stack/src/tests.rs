use std::time::Duration;

use be_block_content::{BlockContent, LiveEdit};
use be_sdk_api::Search;
use be_type_checklist::{Checklist, ChecklistContent};
use be_type_example_counter::{Counter, CounterContent};
use uuid::Uuid;

use super::*;

use crate::calls::*;
use crate::search::Searching;
use be_block_client::Event;

/// A folder of its own, as each file beside the tests is taken for one (`run_apart`).
mod walk {
    use super::*;

    pub(super) mod branches;
}

mod a_batch_given_back_waits_for_its_index_to_move_on_or_a_growing_delay;
mod a_batch_on_an_index_head_the_server_let_go_is_written_on_the_newer_one;
mod a_batch_whose_index_head_keeps_moving_is_given_back_after_a_few_tries;
mod a_block_a_killed_device_made_is_not_deleted_on_another;
mod a_block_a_newer_build_saved_is_not_said_to_be_damaged;
mod a_block_a_shared_one_links_to_shows_as_no_access_and_nowhere_else;
mod a_block_another_build_saved_is_unreadable_until_one_that_reads_is_saved;
mod a_block_deleted_as_the_connection_went_is_not_found_once_it_is_back;
mod a_block_deleted_from_unfiled_remembers_it_and_apps_never_see_its_id;
mod a_block_demoted_to_viewer_stays_listed_with_its_edits_set_aside;
mod a_block_discarded_before_a_restart_is_not_editable_before_a_replica_opens;
mod a_block_file_brings_a_tree_back_as_a_copy;
mod a_block_is_found_by_name_wherever_it_lies_and_offline;
mod a_block_is_indexed_by_the_name_its_commit_carries;
mod a_block_its_parent_stops_listing_is_deleted_until_it_is_listed_again;
mod a_block_just_made_in_a_folder_lists_the_folder_among_its_backrefs;
mod a_block_left_unsealed_that_did_not_open_is_sealed_as_the_connection_comes_back;
mod a_block_left_unsealed_that_does_not_open_holds_up_no_other_and_is_sealed_at_a_later_start;
mod a_block_made_offline_and_damaged_is_offered_to_discard_once_the_server_is_reached;
mod a_block_made_while_a_listing_is_answered_stays_listed;
mod a_block_made_while_the_server_is_silent_shows_and_takes_edits_at_once;
mod a_block_marked_as_refusing_edits_has_the_graphs_watchers_ask_again;
mod a_block_moved_twice_with_both_refused_is_listed_where_it_was;
mod a_block_muted_behind_a_silent_server_takes_edits;
mod a_block_named_before_it_arrives_is_created_with_that_name;
mod a_block_not_on_this_device_loads_until_the_first_connect_ends;
mod a_block_of_a_type_without_a_module_is_found_by_its_name_until_a_full_put;
mod a_block_of_many_documents_walks_its_history_once_to_be_indexed;
mod a_block_offered_to_this_account_is_listed_until_the_offer_is_withdrawn_or_accepted;
mod a_block_offered_to_this_account_leaves_the_offers_once_its_access_ends;
mod a_block_opened_before_the_outbox_drained_counts_each_edit_once;
mod a_block_opened_for_a_child_change_closes_once_it_answers;
mod a_block_opened_on_a_session_journal_older_than_its_head_takes_the_head;
mod a_block_opens_from_what_this_device_saved_before_its_session_is_joined;
mod a_block_partly_of_a_newer_version_is_told_of_until_none_of_it_is;
mod a_block_renamed_after_the_server_was_restored_from_a_backup_is_found_by_that_name;
mod a_block_renamed_in_the_files_is_found_by_its_new_name;
mod a_block_replaced_as_the_connection_drops_keeps_the_edit_before_it;
mod a_block_shared_alone_is_left_out_of_search_as_no_bug;
mod a_block_shared_with_a_new_agent_at_once_is_sealed_to_it;
mod a_block_that_is_nowhere_is_not_made_by_opening_it_and_opens_once_it_is_there;
mod a_block_the_server_refuses_to_make_leaves_the_files_for_the_unsent_edits;
mod a_block_waiting_to_be_placed_leaves_a_search_complete_offline;
mod a_block_whose_first_change_is_damaged_on_this_device_is_offered_to_discard;
mod a_block_whose_first_join_is_refused_for_now_opens_once_it_succeeds;
mod a_block_whose_kept_head_does_not_read_is_told_damaged_alone;
mod a_block_whose_module_does_not_start_is_found_by_its_name_then_its_text;
mod a_block_whose_move_is_set_aside_and_discarded_is_listed_where_it_was;
mod a_block_whose_move_the_server_refuses_is_listed_where_it_was;
mod a_block_whose_reads_fail_is_let_go_and_read_again_after_a_restart;
mod a_block_whose_replica_waits_for_its_heads_objects_does_not_export;
mod a_block_whose_summary_here_is_damaged_is_listed_as_the_server_has_it;
mod a_block_with_a_damaged_change_shows_it_until_it_is_discarded_and_is_edited_on;
mod a_block_with_a_plain_form_is_read_as_a_named_file;
mod a_blocks_first_seal_clears_what_it_was_refused_for_though_its_drain_was_heard_first;
mod a_blocks_members_are_named_by_their_contact_cards_and_others_by_the_server_unverified;
mod a_branch_is_combined_into_another;
mod a_branch_is_made_and_combined_offline;
mod a_branch_moved_elsewhere_while_offline_keeps_both_changes;
mod a_branch_not_on_this_device_is_not_shown_offline_and_holds_up_nothing;
mod a_branch_reads_as_it_was_left_whatever_was_done_on_the_others;
mod a_branch_switched_away_from_as_the_connection_drops_holds_the_edit_made_before_it;
mod a_branch_two_merges_resolved_differently_keeps_both_resolutions;
mod a_catch_up_indexes_a_block_moved_elsewhere_where_it_is_now;
mod a_catch_up_moves_its_watermark_only_past_blocks_that_were_put;
mod a_catch_up_of_blocks_all_indexed_already_ends_with_nothing_else_to_wake_it;
mod a_catch_up_settle_that_fails_to_write_is_settled_again_first;
mod a_catch_up_writes_no_block_its_index_holds_already;
mod a_change_cut_off_once_sent_may_have_been_done_and_one_behind_it_was_not;
mod a_change_of_a_closing_block_waits_for_it_to_go_and_holds_up_no_other_command;
mod a_change_on_no_branch_is_saved_once_it_has_one;
mod a_change_saved_as_the_connection_drops_holds_the_edit_made_before_it;
mod a_change_saved_offline_holds_the_edits_of_a_block_closed_since;
mod a_change_saved_offline_moves_its_branch_once_the_device_reconnects;
mod a_change_set_apart_is_listed_until_it_is_thrown_away;
mod a_chat_first_read_while_the_servers_store_fails_is_read_again;
mod a_chat_message_notifies_the_members_away_who_want_it_through_the_server;
mod a_chat_message_redacted_while_this_device_was_offline_is_not_found_once_it_reconnects;
mod a_chat_message_refused_as_the_outbox_drains_shows_as_not_sent_in_the_open_chat;
mod a_chat_message_refused_once_the_chat_is_closed_is_discarded_among_the_unsent_edits;
mod a_chat_message_refused_once_the_chat_is_closed_is_told_once_and_kept_for_the_chat;
mod a_chat_message_sent_offline_into_a_closed_chat_notifies_once_as_the_outbox_drains;
mod a_chat_message_sent_with_two_editors_open_notifies_once;
mod a_chat_message_still_sending_shows_as_sending_after_a_restart;
mod a_chat_message_told_before_a_restart_is_not_told_again;
mod a_chat_message_unsent_across_a_restart_notifies_once_after_reconnecting;
mod a_chat_opens_with_what_the_device_kept_and_says_when_it_kept_nothing;
mod a_chat_whose_catching_up_was_cut_off_hears_the_rest_once_it_can;
mod a_chat_with_kept_messages_says_that_newer_ones_keep_failing_to_load;
mod a_chats_messages_are_found_by_what_they_say_now;
mod a_chats_unread_count_is_counted_from_its_head_and_the_accounts_reads;
mod a_checklist_and_a_counter_are_held_by_one_peer;
mod a_checkout_no_longer_shown_lets_go_of_what_its_status_read;
mod a_checkout_restored_from_the_deleted_blocks_has_every_branchs_change;
mod a_child_added_while_its_folder_is_renamed_stays_in_it;
mod a_child_moved_into_a_block_is_added_to_its_content;
mod a_child_reordered_in_a_folder_is_listed_in_its_new_place;
mod a_collapsed_folder_inside_a_shown_one_knows_it_has_something_to_expand;
mod a_command_behind_an_attach_whose_join_goes_unanswered_is_carried_out_meanwhile;
mod a_command_that_asks_the_server_waits_for_an_attach_to_end;
mod a_command_that_needs_a_running_stack_is_refused_at_once_without_one;
mod a_commit_in_one_checkout_is_brought_into_another;
mod a_compaction_let_go_leaves_nothing_once_the_idle_host_collects;
mod a_component_started_again_as_its_release_rejoins_hosts;
mod a_conflicting_edit_keeps_every_side_until_one_is_chosen;
mod a_connection_the_server_drops_is_retried_without_moving_a_manual_clock_by_hand;
mod a_copy_goes_on_only_with_all_of_its_tree;
mod a_copy_says_that_it_links_to_what_the_account_cannot_open;
mod a_copy_that_takes_a_while_says_so_until_it_is_made;
mod a_copy_the_stack_stops_amid_leaves_nothing_nobody_names;
mod a_counter_lives_in_the_new_stack_and_survives_a_reconnect;
mod a_damaged_block_a_local_account_holds_is_reset_at_the_start;
mod a_damaged_search_index_is_made_again_and_one_a_newer_build_saved_is_left_alone;
mod a_data_directory_another_process_holds_is_refused;
mod a_debug_print_shows_no_phrase_or_invite_link;
mod a_defined_index_keeps_the_host_busy_until_its_root_is_read_again;
mod a_deleted_block_remembers_where_it_was_until_it_is_restored;
mod a_deleted_database_row_is_no_longer_found;
mod a_detach_has_what_another_device_left_out_of_every_commit;
mod a_detach_waits_for_what_a_kill_left_unsealed_and_names_what_does_not_open;
mod a_device_hosts_only_once_its_component_claims_the_lease;
mod a_device_keeps_its_distributors_address_and_unseals_pushes_to_its_keys;
mod a_device_opens_a_push_from_its_refs_database_with_its_stack_stopped;
mod a_device_that_never_wrote_an_index_hears_what_another_device_indexes;
mod a_device_that_writes_a_move_late_does_not_write_over_the_next;
mod a_discarded_block_opened_before_a_join_says_it_may_be_edited_is_read_only;
mod a_dropped_try_does_not_unsay_that_the_server_is_of_another_build;
mod a_failed_drain_drains_again_when_a_lane_command_ends;
mod a_file_dropped_is_stored_while_a_call_waits_on_a_silent_server;
mod a_file_is_copied_and_exported_though_it_saves_in_parts;
mod a_file_read_before_its_organization_closed_makes_no_block_in_another;
mod a_first_connect_that_fails_is_retried_without_moving_a_manual_clock_by_hand;
mod a_first_edit_refused_for_a_key_not_yet_sealed_lands_once_it_is;
mod a_flush_a_hung_type_module_does_not_answer_holds_up_no_other_block;
mod a_flush_answered_before_the_lease_comes_back_seals_once_it_does;
mod a_flush_counts_a_command_that_waits_for_an_attach_to_end;
mod a_flush_counts_a_move_that_waits_behind_a_command_on_a_silent_server;
mod a_flush_counts_what_was_unsaved_as_it_answers_not_what_was_sent_after;
mod a_flush_seals_what_was_typed_while_the_one_before_it_waited;
mod a_flush_that_runs_ahead_of_an_edit_waiting_behind_a_revoke_seals_it_once_it_runs;
mod a_flush_waiting_its_turn_leaves_the_stack_able_to_end_and_an_edit_does_not;
mod a_flush_waits_for_an_edit_sent_to_a_block_still_opening;
mod a_folder_a_newer_build_wrote_is_asked_before_a_checkout_or_fork_is_made_in_it;
mod a_folder_another_device_fills_is_followed_with_only_what_is_shown_mirrored;
mod a_folder_edited_after_a_move_took_it_away_comes_back_with_what_is_in_it;
mod a_folder_is_not_listed_again_for_the_blocks_made_in_it;
mod a_folder_is_versioned_copied_and_undone_offline;
mod a_folder_lists_a_new_child_before_its_edit_is_sealed;
mod a_folder_made_offline_lists_what_is_in_it_after_restarts;
mod a_folder_made_offline_where_access_was_lost_is_told_once_and_discarded_with_its_notes;
mod a_folder_moved_to_another_workspace_is_searched_there_with_what_was_never_listed;
mod a_folder_says_that_something_in_it_does_not_read;
mod a_folder_shared_again_after_it_was_taken_back_while_it_was_listed_is_found;
mod a_folder_that_does_not_list_a_block_put_back_is_told_of_where_its_list_is_wrong;
mod a_folder_versioned_as_the_connection_drops_holds_the_edit_made_before_it;
mod a_folder_versioned_the_moment_it_is_made_waits_for_it_to_be_sent;
mod a_folder_whose_share_is_taken_back_leaves_the_mirror_with_what_is_in_it;
mod a_folders_order_is_read_from_its_content_online_and_offline;
mod a_fork_pulls_and_pushes_offline;
mod a_fork_pulls_and_pushes_through_its_upstream;
mod a_half_open_connection_is_noticed_and_the_peer_reconnects;
mod a_held_block_a_newer_build_wrote_is_left_as_it_is;
mod a_held_block_some_of_which_is_damaged_keeps_the_rest;
mod a_held_block_stays_open_when_its_editors_close;
mod a_held_block_whose_known_head_was_replaced_reads_the_next_and_is_not_reset;
mod a_held_clock_is_offered_a_modules_timer_only_while_nothing_is_in_flight;
mod a_holder_cut_off_before_it_seals_leaves_its_edits_to_the_next_holder;
mod a_host_answers_the_newest_of_two_handshakes_sent_while_the_first_was_checked;
mod a_join_members_sends_held_back_by_the_server_are_sent_again_in_order;
mod a_join_waits_for_this_devices_replica_of_the_block_to_leave;
mod a_joined_channel_opens_to_its_host_and_again_to_the_next;
mod a_keystroke_copies_no_more_of_a_large_graph_than_of_a_small_one;
mod a_late_answer_to_a_publish_takes_a_folder_back_to_no_older_head;
mod a_lease_held_here_passes_to_a_peer_that_claims_it;
mod a_linked_block_moved_out_of_view_shows_as_no_access_not_where_it_was;
mod a_listing_fails_unless_another_connection_replaced_the_one_it_was_asked_on;
mod a_listing_the_server_fails_is_asked_again_by_itself_ever_less_often;
mod a_listing_the_servers_store_fails_is_a_failure_and_no_empty_answer;
mod a_local_account_finds_the_text_it_wrote;
mod a_local_accounts_stack_saves_with_no_server;
mod a_locked_block_is_told_unreadable_no_more_and_one_opening_again_is_as_before;
mod a_long_queue_the_mirror_does_not_hold_is_asked_for_a_block_at_most_twice;
mod a_long_text_is_found_by_every_part_after_an_edit_reads_one;
mod a_member_is_admitted_hears_its_host_and_goes_when_revoked;
mod a_member_that_asks_faster_than_its_host_reads_is_dropped;
mod a_member_that_handshakes_again_is_admitted_again_and_goes_when_banned;
mod a_merge_conflict_shows_both_versions_and_keeps_the_one_chosen;
mod a_merge_of_an_open_block_the_server_refuses_is_not_copied_nor_sent_again_until_an_edit_makes_it_pass;
mod a_message_written_after_a_late_join_is_cut_off_shows_as_sending;
mod a_move_another_device_left_half_done_is_finished_here;
mod a_move_of_one_chats_read_place_recounts_that_chat_alone;
mod a_move_taken_back_just_before_a_crash_stays_taken_back;
mod a_move_that_fails_after_the_next_leaves_the_blocks_to_be_written_again;
mod a_move_that_is_refused_indexes_nothing;
mod a_name_the_server_refuses_is_taken_back_in_the_files;
mod a_new_block_replaced_before_the_server_has_it_holds_the_replacement;
mod a_new_branch_takes_the_change_along_and_undoing_it_loses_none;
mod a_new_branch_undone_as_the_connection_drops_gives_back_the_edit_made_on_it;
mod a_new_device_gets_the_identity_secret_by_typing_its_code_on_an_open_one;
mod a_new_name_stays_shown_until_the_server_answers;
mod a_note_in_a_folder_of_a_shared_checkout_stays_there_as_it_is_edited;
mod a_note_kept_in_a_presentation_is_on_one_slide_however_often_it_is_written;
mod a_note_made_and_deleted_before_a_kill_is_deleted_after_it;
mod a_note_moved_out_as_a_move_is_cut_off_does_not_stop_it_for_good;
mod a_note_restored_once_its_folder_may_be_edited_again_is_found_before_it_is_sent;
mod a_note_typed_in_while_its_move_waits_is_indexed_only_where_the_server_has_it;
mod a_note_with_nothing_in_it_goes_and_comes_with_its_branch;
mod a_note_written_outside_its_session_is_taken_as_written;
mod a_pairing_ends_after_as_many_wrong_answers_as_it_tries;
mod a_part_an_editor_puts_is_held_for_its_block_once_the_server_has_it;
mod a_paste_too_large_to_relay_is_acknowledged_to_its_editor;
mod a_peer_rejoins_what_was_open_when_the_server_comes_back;
mod a_peers_edit_during_a_gesture_here_reaches_editors_beneath_it;
mod a_picked_file_becomes_a_block_of_the_type_that_claims_it;
mod a_picture_given_something_that_stands_otherwise_is_drawn_anew_or_goes;
mod a_picture_of_more_blocks_than_the_mirror_lists_is_kept;
mod a_picture_that_may_show_another_block_stays_on_the_device_that_drew_it;
mod a_push_opens_through_the_stack_running_in_its_organization;
mod a_push_opens_while_a_call_waits_on_a_silent_server;
mod a_queued_block_the_mirror_cannot_place_is_dropped_and_counted;
mod a_queued_block_two_folders_down_is_placed_and_indexed_though_the_mirror_holds_neither;
mod a_read_answered_after_a_later_one_stored_is_not_stored;
mod a_reader_without_edit_keeps_its_thumbnail_on_this_device_alone;
mod a_recheck_drops_only_the_admission_it_checked;
mod a_reconnected_session_hears_the_edits_of_what_it_versions;
mod a_redactions_removal_outlasts_an_edit_the_clock_estimate_lags;
mod a_rejoin_after_a_drain_that_failed_counts_each_edit_once;
mod a_rename_of_a_block_this_account_may_only_view_says_why_it_is_not_made;
mod a_replica_on_an_older_head_does_not_take_back_the_one_its_block_is_listed_at;
mod a_reply_calls_back_once_what_its_command_did_can_be_read;
mod a_reply_that_is_not_answered_calls_back_nothing;
mod a_restore_on_a_peer_keeps_the_state_it_replaced;
mod a_restore_sent_as_the_stack_stops_is_made_once_it_runs_again;
mod a_restore_the_stack_stops_amid_is_told;
mod a_restore_the_stack_stops_amid_keeping_what_it_replaces_is_finished;
mod a_restore_waits_for_no_other_blocks_order;
mod a_restore_whose_disk_keeps_nothing_changes_nothing;
mod a_row_of_unsent_edits_says_why_its_own_block_is_listed;
mod a_saved_change_is_undone_and_later_edits_stay;
mod a_seal_made_as_the_connection_dropped_and_merged_with_a_rename_counts_its_edit_once;
mod a_seal_made_while_a_join_holding_kept_edits_is_held_lands_each_edit_once;
mod a_seal_refused_for_a_long_name_is_saved_once_the_name_is_short_and_holds_no_other_block_up;
mod a_seal_the_connection_loses_is_kept_and_published_after_reconnect;
mod a_seal_the_server_refuses_as_the_outbox_drains_is_told_until_the_edit_is_undone;
mod a_seal_the_server_refuses_of_a_closed_block_stays_told_until_the_block_moves_on;
mod a_seal_whose_publish_was_lost_trims_the_journal_when_the_outbox_drains_it;
mod a_search_answers_the_names_there_are_and_again_as_one_changes;
mod a_search_finds_a_hit_worse_than_all_that_it_leaves_out;
mod a_search_finds_what_another_device_indexes_while_this_one_is_online;
mod a_search_index_is_tried_again_when_the_reason_it_failed_has_passed;
mod a_search_index_made_before_the_server_has_its_root_is_made_again_without_an_error;
mod a_search_index_set_aside_is_tried_again_after_a_growing_delay;
mod a_search_index_that_could_not_reach_the_server_is_made_on_the_next_connection;
mod a_search_index_that_fails_every_write_waits_for_the_next_connection;
mod a_search_index_the_server_refuses_to_make_is_no_unsent_edit;
mod a_search_index_write_that_could_not_reach_the_server_waits_for_the_next_connection;
mod a_search_index_write_that_fails_is_queued_again;
mod a_search_index_write_the_server_refuses_is_no_unsent_edit;
mod a_search_shows_its_answer_while_it_runs_again;
mod a_second_checkout_copies_the_tree_under_the_same_local_ids;
mod a_second_host_hears_the_players_it_inherits_join_once;
mod a_server_gone_silent_while_contacts_sync_holds_up_no_open_or_edit;
mod a_server_of_another_build_is_asked_again_only_minutes_later;
mod a_server_of_another_build_is_said_to_be_one;
mod a_server_of_another_build_is_said_until_it_is_this_one_again;
mod a_server_that_says_the_account_has_no_key_never_has_a_device_replace_its_own;
mod a_share_left_unanswered_as_the_stack_stops_is_told;
mod a_share_link_asked_of_a_silent_server_holds_up_no_edit;
mod a_share_made_offline_is_refused_to_the_caller_not_kept_as_an_error;
mod a_shared_block_listed_before_its_key_is_sealed_unlocks_once_it_is;
mod a_simulated_access_caps_a_blocks_access_and_tells_the_graphs_watchers;
mod a_stack_whose_copy_does_not_read_stops_at_once_and_opens_once_started_over;
mod a_stack_whose_copy_is_a_newer_builds_says_so_and_never_starts_over;
mod a_status_after_a_version_command_reads_nothing_the_command_read;
mod a_step_is_undone_on_its_branch_while_another_is_shown;
mod a_stop_from_the_background_behind_a_silent_server_loses_nothing_made_since;
mod a_stopped_clocks_frame_waits_for_no_command_held_for_the_server;
mod a_sync_error_clears_once_nothing_waits_to_be_sent;
mod a_take_returns_once_an_earlier_take_has_told_what_it_took;
mod a_terminal_host_answers_this_peer_through_the_blocks_session;
mod a_terminal_host_takes_the_lease_of_a_session_this_peer_opened_first;
mod a_terminal_hosts_be_is_the_deployments_or_one_built_here;
mod a_text_a_branch_lacks_is_not_found_while_that_is_shown;
mod a_text_rewritten_by_two_clients_in_turn_holds_the_second;
mod a_third_partys_junk_answer_does_not_end_a_pairing;
mod a_thumbnail_drawn_again_with_the_same_picture_seals_only_its_header;
mod a_thumbnail_drawn_again_with_the_same_picture_uploads_only_its_header_and_reads_after_a_rotation;
mod a_thumbnail_drawn_in_the_other_theme_is_kept_on_this_device_alone;
mod a_thumbnail_is_kept_and_is_current_until_its_blocks_content_changes;
mod a_thumbnail_is_left_out_of_search;
mod a_thumbnail_reference_to_any_other_block_names_no_thumbnail;
mod a_thumbnail_that_does_not_decode_is_none_and_is_replaced;
mod a_transient_version_failure_is_retried_on_the_backoff_and_on_reconnecting;
mod a_type_module_that_stops_is_started_again_with_the_edits_it_had_not_sealed;
mod a_version_command_under_way_as_a_local_accounts_stack_stops_is_finished;
mod a_version_command_waiting_on_a_silent_server_holds_up_no_edit;
mod a_version_holds_the_change_of_a_closing_block_asked_before_it;
mod a_version_status_that_failed_waits_for_its_inputs_or_its_kind_of_news;
mod a_version_waiting_for_the_servers_order_as_the_stack_stops_is_told_not_made;
mod a_viewer_finds_blocks_by_name_until_their_access_ends;
mod a_wait_returns_for_an_update_it_took_itself;
mod a_workspace_made_here_gets_its_index_once_the_peer_kept_its_creation;
mod an_acceptance_over_the_accounts_bound_says_so_in_the_hosts_words;
mod an_account_unlocks_with_its_recovery_phrase;
mod an_admit_a_recheck_ran_beside_is_checked_again;
mod an_agents_bundle_holds_a_token_only_without_a_proxy;
mod an_app_changes_only_a_blocks_agent_the_person_made_even_as_an_administrator;
mod an_app_hidden_while_the_server_answers_keeps_its_connection;
mod an_edit_a_kill_left_unsealed_is_sent_though_nothing_opens_its_block;
mod an_edit_a_silent_server_has_yet_to_order_is_in_a_commit_soon_after_the_app_is_hidden;
mod an_edit_an_undo_and_an_edit_kept_across_a_crash_all_land;
mod an_edit_counts_as_unsaved_until_the_device_keeps_it_though_the_server_does_not_answer;
mod an_edit_in_a_block_opened_offline_is_lacking_until_it_is_published;
mod an_edit_left_unsent_when_a_switch_reads_its_block_is_sent_and_written_over_once;
mod an_edit_made_across_a_takeover_is_kept;
mod an_edit_made_offline_after_a_crash_is_sealed_apart_from_one_the_server_ordered;
mod an_edit_made_offline_is_lacking_until_the_drain_publishes_it;
mod an_edit_made_offline_survives_a_restart_and_reaches_the_server_on_reconnect;
mod an_edit_made_offline_to_a_note_changed_elsewhere_is_held_once_the_merge_publishes;
mod an_edit_made_online_after_edits_numbered_offline_on_a_server_with_no_journal_is_heard;
mod an_edit_made_while_a_switch_writes_its_block_is_merged_in;
mod an_edit_never_answered_is_undone_once_its_merge_lands;
mod an_edit_numbered_offline_as_an_earlier_offline_seal_counts_is_not_taken_for_sealed;
mod an_edit_of_the_checkout_a_version_command_writes_is_kept;
mod an_edit_sealed_offline_by_a_fast_clock_is_stamped_again_and_counted_once;
mod an_edit_sealed_offline_onto_a_seal_the_server_lost_lands_once;
mod an_edit_submitted_before_a_crash_that_reaches_the_server_after_it_is_given_again_lands_once;
mod an_edit_submitted_just_before_a_crash_is_sent_once_and_the_next_edit_lands;
mod an_edit_the_server_ordered_before_a_crash_lands_once_after_another_device_sealed_it;
mod an_edit_the_server_took_is_held_though_it_refused_the_one_after;
mod an_edit_to_a_block_made_editable_again_after_its_edits_were_discarded_lands_once_across_a_crash;
mod an_edit_two_devices_seal_counts_once_as_their_seals_merge;
mod an_edit_typed_here_and_not_yet_sent_when_a_switch_writes_its_block_is_not_doubled;
mod an_edit_undone_under_a_merge_the_server_refused_is_saved_and_told_no_more;
mod an_edit_waiting_behind_one_refused_for_now_still_shows_as_sending;
mod an_editor_of_a_block_no_module_opens_is_told_it_failed;
mod an_empty_message_reaches_the_host_on_the_open_channel;
mod an_empty_search_request_is_not_a_change;
mod an_error_that_is_not_about_sending_outlasts_a_device_in_step;
mod an_export_has_the_edit_made_just_before_it;
mod an_idle_peer_never_wakes_its_worker;
mod an_import_a_stop_comes_in_the_middle_of_offline_is_kept_whole;
mod an_import_offline_into_a_folder_this_device_does_not_know_is_told;
mod an_imported_tree_shows_at_once_and_moves_once_it_is_uploaded;
mod an_index_over_the_merge_cap_is_compacted_while_idle_and_answers_the_same;
mod an_index_over_the_merge_cap_is_left_alone_on_battery;
mod an_invitation_code_opened_as_a_contact_link_is_refused;
mod an_invitation_the_host_makes_opens_the_block_to_the_one_it_admits;
mod an_invite_link_joins_the_organization_and_makes_the_two_contacts;
mod an_older_head_of_a_note_a_branch_lacks_lists_it_nowhere;
mod an_older_version_restored_as_the_connection_drops_keeps_the_edit_before_it;
mod an_older_version_restored_offline_keeps_the_edit_before_it;
mod an_older_version_restored_offline_keeps_the_edit_before_it_where_another_device_saved;
mod an_older_version_restored_while_the_server_is_silent_keeps_the_edit_before_it;
mod an_open_chat_far_behind_shows_the_newest_page_and_reads_the_rest_when_asked;
mod an_open_editor_goes_on_from_the_servers_head_after_a_refusal;
mod an_ordered_seal_set_aside_counts_once_when_its_restore_is_accepted;
mod an_organizations_unsent_edits_are_discarded_once_the_grace_period_passes;
mod an_owed_seal_keeps_only_a_hurried_driver_waiting;
mod an_undo_made_while_the_server_is_silent_survives_a_crash;
mod an_undo_while_a_move_waits_is_refused_and_told;
mod an_unknown_content_type_has_no_content_in_the_new_stack;
mod an_unread_count_that_failed_offline_is_tried_again_on_reconnecting;
mod another_account_opened_behind_a_silent_server_leaves_every_edit_on_the_disk;
mod backing_off_waits_longer_after_each_failure_up_to_a_ceiling;
mod blocks_made_in_a_folder_offline_are_in_it_after_restarts;
mod blocks_made_offline_just_before_a_kill_are_in_their_folder;
mod blocks_made_online_just_before_a_kill_are_in_their_folder;
mod blocks_moved_renamed_and_deleted_offline_reach_the_server_on_reconnect;
mod blocks_renamed_moved_and_deleted_in_folders_offline_stay_so_after_restarts;
mod blocks_set_aside_together_are_told_in_one_notice_and_each_once;
mod blocks_that_stay_queued_for_search_hold_up_none_behind_them;
mod calls_reach_the_server_in_the_order_they_were_made;
mod closing_a_block_while_the_server_is_silent_holds_up_no_edit;
mod content_the_server_refuses_is_not_copied_nor_sent_again_until_an_edit_makes_it_pass;
mod discarding_the_unsent_edits_of_a_block_demoted_mid_edit_leaves_nothing_of_it_kept;
mod edits_a_full_disk_takes_no_more_of_are_told_unsaved_and_written_once_it_does;
mod edits_are_written_together_two_seconds_after_the_first;
mod edits_deeper_than_the_merge_base_walk_are_merged_over_the_head_the_command_read;
mod edits_kept_that_are_damaged_close_the_block_until_they_are_discarded;
mod edits_that_wait_for_a_key_are_told_of_in_one_notice_until_it_comes;
mod edits_that_would_count_twice_are_told_once_however_the_block_moves_on;
mod edits_typed_after_a_demotion_stay_discarded_once_the_block_is_editable_again;
mod every_seal_of_the_order_made_on_the_journals_base_trims_it;
mod flushing_seals_what_the_sessions_hold_and_leaves_them_live;
mod going_to_the_background_is_done_once_the_device_holds_what_was_edited_whatever_the_server_does;
mod going_to_the_background_is_done_only_once_what_can_be_sealed_is;
mod going_to_the_background_waits_for_what_the_lane_holds_up;
mod history_shows_before_the_names_of_its_versions_come;
mod hits_as_good_as_each_other_come_in_one_order_wherever_they_are_looked_for;
mod hits_go_by_the_names_read_after_they_were_shown;
mod kept_edits_that_do_not_open_are_told_once_and_the_block_opens_without_them;
mod many_blocks_are_indexed_in_few_writes;
mod moving_a_block_counts_who_may_view_it_then_and_not_before;
mod names_as_good_as_each_other_come_in_one_order_on_every_device;
mod names_of_a_workspace_not_kept_offline_are_listed_again_after_a_restart;
mod names_that_left_a_tree_while_this_device_was_away_for_months_are_not_found;
mod news_is_taken_by_number;
mod news_of_an_older_head_after_a_flush_keeps_the_head_the_replica_reported;
mod offline_a_block_is_out_of_reach_while_this_device_lacks_every_head;
mod offline_a_read_or_a_discard_works_out_its_blocks_reach_again_and_no_others;
mod only_a_gone_or_unreadable_block_named_as_a_thumbnail_names_none;
mod presence_crosses_between_this_peer_and_another;
mod removing_an_agent_the_server_no_longer_has_succeeds;
mod replacing_content_reaches_a_block_open_or_not;
mod revision_history_previews_and_restores_saved_content;
mod rewrites_of_one_line_on_two_offline_devices_merge_with_a_conflict;
mod roots_listed_offline_after_a_restart_keep_their_author;
mod seals_made_offline_above_a_seal_the_drain_merged_count_each_edit_once;
mod stopping_returns_while_a_connect_goes_unanswered;
mod taking_a_share_back_rotates_its_keys_and_reseals_the_open_block;
mod the_host_catches_up_what_other_devices_wrote_and_masks_what_left_the_tree;
mod the_mutes_offers_and_notices_are_read_through_their_numbered_reads;
mod the_organizations_settings_are_held_but_never_listed_at_the_root;
mod the_search_index_queue_forgets_what_can_no_longer_be_indexed;
mod the_search_text_cap_cuts_on_a_character;
mod the_stack_publishes_the_device_as_told;
mod the_version_cache_keeps_only_the_trees_and_commits_used_last;
mod those_waiting_for_one_link_share_that_its_server_is_out_of_reach;
mod two_accounts_become_contacts_by_a_link_and_share_a_block;
mod two_devices_that_edit_one_note_offline_merge_once_both_reconnect;
mod two_peers_of_one_organization_share_a_counter;
mod typing_goes_on_while_a_past_versions_child_is_read;
mod typing_goes_on_while_a_restore_waits_for_the_server;
mod typing_goes_on_while_open_blocks_are_saved_for_a_version_or_an_export;
mod typing_goes_on_while_the_server_is_asked_about_its_block;
mod typing_is_kept_while_a_copy_waits_for_the_server;
mod typing_shows_while_the_server_is_silent_and_stopping_does_not_wait_on_it;
mod undo_leaves_the_hosts_own_edits_alone;
mod undo_steps_back_through_what_this_peer_did;
mod version_history_lists_the_commits_kept_here_with_the_head_here_current;
mod what_a_block_that_left_a_tree_became_is_read_again_when_a_read_of_it_fails;
mod what_a_device_shows_is_what_the_last_of_its_editors_to_say_shows;
mod what_a_flush_writes_is_told_while_the_worker_waits_for_a_type_module;
mod what_a_note_read_as_that_was_thinned_away_stops_no_move;
mod what_a_stop_forgets_is_gone_from_the_disk;
mod what_an_editor_shows_before_its_block_opens_is_told_once_it_does;
mod what_another_device_typed_in_a_note_a_move_took_away_is_listed_and_kept;
mod what_does_not_combine_with_a_damaged_version_is_told_once_and_waits;
mod what_is_imported_is_found_by_search;
mod what_is_refused_as_the_stack_stops_is_told;
mod what_is_restored_while_another_device_holds_the_lease_counts_once_on_both;
mod what_is_sent_after_the_app_was_in_the_background_counts_until_it_is_carried_out;
mod what_is_typed_as_edit_access_is_lost_is_set_aside_and_counts_once_when_restored;
mod what_is_typed_is_found_through_the_workspaces_search_index;
mod what_is_typed_while_a_log_waits_for_an_update_survives_a_restart;
mod what_is_typed_while_a_reconnect_waits_on_a_silent_server_survives_a_crash;
mod what_is_typed_while_a_seal_waits_on_a_silent_server_survives_a_crash_and_is_sent_once;
mod what_is_written_offline_is_found_by_search;
mod what_keeps_edits_back_for_two_reasons_is_told_once_of_each;
mod what_one_of_two_accounts_puts_on_a_branch_is_there_for_both;
mod what_only_its_owner_reads_is_not_copied;
mod what_only_moves_how_much_is_left_to_save_is_told_from_what_the_page_shows;
mod what_two_devices_do_on_branches_apart_is_all_there;
mod what_waits_behind_a_silent_server_as_the_stack_stops_is_kept_in_order;
mod what_waits_behind_an_import_as_the_stack_stops_is_kept;
mod what_waits_is_written_as_the_app_goes_away_whatever_the_worker_waits_for;
mod what_waits_to_be_restored_in_a_workspace_not_kept_outlives_a_stop;
mod what_was_made_offline_stays_shown_when_the_connection_goes_again_mid_merge;
mod who_hosts_a_block_this_device_left_is_not_taken;
mod words_shown_on_a_branch_that_has_the_note_empty_are_its_change;
#[cfg(not(target_os = "android"))]
#[cfg(not(target_os = "android"))]

struct Editor<C: LiveEdit> {
    block: Uuid,
    id: u64,
    /// The app the editor is, which the host checks an append against.
    app: &'static str,
    mirror: be_sdk_type_guest::editor::EditorMirror<C>,
    received: Vec<be_sdk_type_guest::editor::ToEditor>,
}

impl<C: LiveEdit + Clone + Default> Editor<C> {
    fn attach(block: Uuid) -> Self {
        Self::attach_as(block, "be3.test")
    }

    /// An editor of the app `app`: the one whose module serves the block's type, to append to
    /// its log.
    fn attach_as(block: Uuid, app: &'static str) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        attach(block, C::CONTENT_TYPE, id, true);
        let mut editor = Self {
            block,
            app,
            id,
            mirror: be_sdk_type_guest::editor::EditorMirror::default(),
            received: Vec::new(),
        };
        editor.send(be_sdk_type_guest::editor::FromEditor::Resend);
        editor
    }

    fn send(&mut self, message: be_sdk_type_guest::editor::FromEditor) {
        from_editor(self.block, self.id, self.app, &message.encode());
    }

    fn pump(&mut self) {
        for (block, frame) in take_editor_frames(self.id) {
            if block != self.block {
                continue;
            }
            let Some(message) = be_sdk_type_guest::editor::ToEditor::decode(&frame) else {
                continue;
            };
            self.received.push(message.clone());
            if let Some(answer) = self.mirror.receive(message) {
                self.send(answer);
            }
        }
    }

    fn wait(&mut self, what: &str, done: impl Fn(&C) -> bool) {
        let id = self.id;
        loop {
            self.pump();
            if self.mirror.content().is_some_and(&done) {
                return;
            }
            crate::wait_for_frames(what, id);
        }
    }

    /// Waits for frames until `done` holds of the editor.
    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let id = self.id;
        loop {
            self.pump();
            if done(self) {
                return;
            }
            crate::wait_for_frames(what, id);
        }
    }

    fn content(&self) -> &C {
        self.mirror
            .content()
            .expect("the editor was sent its content")
    }

    fn operate(&mut self, operation: C::Op) {
        let message = self
            .mirror
            .operate(None, operation)
            .expect("an editor operates once it has content");
        self.send(message);
    }

    fn take_received(&mut self) -> Vec<be_sdk_type_guest::editor::ToEditor> {
        self.pump();
        std::mem::take(&mut self.received)
    }
}

impl Editor<be_type_chat::ChatContent> {
    /// What each message of the chat's log this editor holds says, deleted ones left out.
    fn messages(&self) -> Vec<String> {
        be_type_chat::ChatLog::of(self.mirror.log())
            .messages()
            .filter(|shown| shown.deleted.is_none())
            .filter_map(|shown| shown.body.clone())
            .collect()
    }

    /// What each message this device sent that the server has not taken says.
    fn kept(&self) -> Vec<String> {
        self.mirror
            .kept()
            .filter_map(|(_, bytes)| match be_type_chat::ChatEntry::decode(bytes)? {
                be_type_chat::ChatEntry::Message { body, .. } => Some(body),
                _ => None,
            })
            .collect()
    }
}

fn chat_message(body: &str) -> Vec<u8> {
    let entry = be_type_chat::ChatEntry::Message {
        time: 0,
        body: body.to_owned(),
        reply_to: None,
        attachments: Vec::new(),
    };
    entry.encode()
}

/// A chat this device made that the server has.
fn made_chat() -> Uuid {
    let chat = Uuid::new_v4();
    create(
        chat,
        be_type_chat::ChatContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Lunch"),
        Some(be_type_chat::ChatContent::default().written()),
        false,
    );
    flush_and_send();
    chat
}

/// An editor of `chat` that asked for its newest messages, as the chat's app does.
fn opened_chat(chat: Uuid) -> Editor<be_type_chat::ChatContent> {
    let mut editor = Editor::attach_as(chat, "be3.chat");
    editor.wait("was sent the chat", |_: &be_type_chat::ChatContent| true);
    let (_, read) = editor.mirror.read_log(None, 100);
    editor.send(read);
    editor
}

impl<C: LiveEdit> Drop for Editor<C> {
    fn drop(&mut self) {
        detach(self.block, self.id);
    }
}

/// The stack's harness (`crate::testing::Harness`) on a server of the test's own, with what
/// this crate's tests add: a relay the stack may reach the server through, and the server.
pub struct Harness {
    // Dropped first: a relay goes offline before the stack stops, so stopping's flush does not
    // wait for its time limit (`FLUSH_TIMEOUT`) behind a request the test left stalled or held
    // there.
    relay: Option<Relayed>,
    // Then the stack stops, before its server goes.
    harness: crate::testing::Harness,
    server: be_host_server::testing::Server,
}

/// Whether a call is what a device asks the server first as it attaches.
fn attaches(method: be_wasm_ops::MethodId, args: &[u8]) -> bool {
    method == be_block_protocol::server::__args::SERVER_READ
        && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
            .is_some_and(|asked| matches!(asked.query, be_block_protocol::Query::ServerInfo))
}

/// The harness's relay, which goes offline when the harness is dropped.
struct Relayed(std::sync::Arc<be_block_fault_relay::Relay>);

impl Drop for Relayed {
    fn drop(&mut self) {
        self.0.offline(true);
    }
}

impl std::ops::Deref for Harness {
    type Target = crate::testing::Harness;

    fn deref(&self) -> &Self::Target {
        &self.harness
    }
}

impl std::ops::DerefMut for Harness {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.harness
    }
}

impl Harness {
    pub fn start() -> Self {
        Self::serving(be_host_server::testing::Options::default())
    }

    /// A harness whose server pushes to Web Push endpoints on loopback (`PushService`).
    fn pushing() -> Self {
        Self::serving(be_host_server::testing::Options {
            push: be_server::push::PushConfig {
                allow_local_endpoints: true,
                fcm: None,
                hosts: vec!["127.0.0.1".to_owned()].into(),
            },
            ..be_host_server::testing::Options::default()
        })
    }

    /// A harness whose server lets an account send a lease holder only `burst` host-channel
    /// messages at once before it holds them back (`ErrorCode::SlowDown`).
    fn holding_host_messages_after(burst: f64) -> Self {
        Self::serving(be_host_server::testing::Options {
            host_message_burst: Some(burst),
            ..be_host_server::testing::Options::default()
        })
    }

    /// A harness whose stack reaches the server through a relay (`relay`).
    fn relayed() -> Self {
        Self::start().through_a_relay()
    }

    /// The harness with its stack behind a relay, which the devices online already are not.
    fn through_a_relay(self) -> Self {
        let Self {
            harness, server, ..
        } = self;
        let relay = server.relay();
        Self {
            harness: harness.reached_at(format!("http://{}", relay.address())),
            relay: Some(Relayed(relay)),
            server,
        }
    }

    /// A clock the waits move on to the stack's next reconnect, which nobody else would.
    fn on_driven_clock(self) -> Self {
        self.on_clock(be_block_client::Clock::driven())
    }

    fn on_manual_clock(self) -> Self {
        self.on_clock(be_block_client::Clock::manual())
    }

    fn on_clock(self, clock: be_block_client::Clock) -> Self {
        let Self {
            harness,
            relay,
            server,
        } = self;
        Self {
            harness: harness.on_clock(clock),
            relay,
            server,
        }
    }

    fn relay(&self) -> &be_block_fault_relay::Relay {
        &self
            .relay
            .as_ref()
            .expect("the harness was started with a relay")
            .0
    }

    /// A chat editor of `block`, which opens it, once the open asked to join its session.
    fn attach_until_it_joins(&self, block: Uuid) -> Editor<be_type_chat::ChatContent> {
        let mut joins = self.joins(block);
        let editor = Editor::<be_type_chat::ChatContent>::attach_as(block, "be3.chat");
        runtime()
            .block_on(joins.wait_for(|joins| *joins > 0))
            .expect("opening the block asked to join its session");
        editor
    }

    /// Counts the joins of `block`'s session the stack asks the server for from now on.
    fn joins(&self, block: Uuid) -> tokio::sync::watch::Receiver<u64> {
        self.relay().count(move |method, args| {
            method == be_block_protocol::server::__args::SERVER_READ
                && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs,
                >(args)
                .is_some_and(|asked| {
                    matches!(
                        asked.query,
                        be_block_protocol::Query::Session { block: joined, .. } if joined == block
                    )
                })
        })
    }

    fn open_until_it_joins(&self, block: Uuid, content_type: Uuid) {
        let mut joins = self.joins(block);
        open(block, content_type);
        runtime()
            .block_on(joins.wait_for(|joins| *joins > 0))
            .expect("opening the block asked to join its session");
    }

    /// Drops the connection and reconnects, up to where the device is signed in and what it asks
    /// the server as it attaches is held back (`Relay::hold_requests`).
    fn reconnect_unanswered(&self) {
        self.relay().offline(true);
        wait_until("noticed the server was gone", |shared| !shared.connected);
        let mut attaching = self.relay().count(attaches);
        self.relay().hold_requests_at(std::sync::Arc::new(attaches));
        self.relay().offline(false);
        retry_now();
        runtime()
            .block_on(attaching.wait_for(|asked| *asked > 0))
            .expect("the device asks the server as it attaches");
    }

    fn miss_a_ping(&self) {
        let mut due = crate::wait_until("connected, with a ping due", |shared| {
            shared
                .connected
                .then(|| shared.connection_due.clone())
                .flatten()
        });
        runtime().block_on(async {
            loop {
                let at = *due.borrow_and_update();
                let now = self.clock.now();
                if at > now {
                    self.clock.advance(at - now);
                }
                if due.changed().await.is_err() {
                    return;
                }
            }
        });
        wait_until("noticed the connection was gone", |shared| {
            !shared.connected
        });
    }

    fn serving(options: be_host_server::testing::Options) -> Self {
        let server = be_host_server::testing::Server::with(options);
        let counter = server.account("Counter");
        let harness = crate::testing::Harness::start(crate::testing::SignIn {
            url: server.url(),
            account: counter.id,
            token: server.token(counter.id),
            email: counter.email,
        });
        Self {
            harness,
            relay: None,
            server,
        }
    }

    /// Stops the server, as a device losing its connection finds it: the stack keeps what it
    /// does until `start_server` brings it back at the same address.
    fn stop_server(&mut self) {
        self.server.stop();
    }

    /// Starts the server again on the same data and address after `stop_server`.
    fn start_server(&mut self) {
        self.server.start_again();
    }

    async fn outside_peer(
        &self,
    ) -> std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>> {
        outside_peer(self.outside_config()).await
    }
}

async fn outside_peer(
    config: be_block_client::PeerConfig,
) -> std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>> {
    let peer = be_block_client::Peer::connect(config, be_block_store::MemoryStore::new())
        .await
        .expect("a second peer joins the organization");
    std::sync::Arc::new(peer)
}

struct Outside {
    runtime: tokio::runtime::Runtime,
    local: tokio::task::LocalSet,
    session: Option<be_tool_cli::replica::Session<be_block_store::MemoryStore, CounterContent>>,
}

struct Seen {
    count: Option<i64>,
    presence: Vec<be_sdk_type_guest::editor::PeerPresence>,
}

impl Outside {
    fn counter(harness: &Harness, block: Uuid) -> Self {
        Self::open(harness.outside_config(), block, true)
    }

    fn joining(harness: &Harness, block: Uuid) -> Self {
        Self::open(harness.outside_config(), block, false)
    }

    fn open(config: be_block_client::PeerConfig, block: Uuid, create: bool) -> Self {
        let runtime = runtime();
        let local = tokio::task::LocalSet::new();
        let session = local.block_on(&runtime, async move {
            let peer = outside_peer(config).await;
            if create {
                peer.ensure::<CounterContent>(block, be_block_graph::BlockParent::Root)
                    .await
                    .expect("the counter is created");
            }
            be_tool_cli::replica::Session::open(
                peer,
                block,
                super::types::sources().await,
                Vec::new(),
            )
            .await
            .expect("the outside peer opens the counter")
        });
        Self {
            runtime,
            local,
            session: Some(session),
        }
    }

    fn session(
        &mut self,
    ) -> &mut be_tool_cli::replica::Session<be_block_store::MemoryStore, CounterContent> {
        self.session
            .as_mut()
            .expect("the outside peer has not left")
    }

    fn peer(&mut self) -> std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>> {
        std::sync::Arc::clone(self.session().peer())
    }

    fn is_holder(&mut self) -> bool {
        self.session().is_holder()
    }

    fn claim(&mut self) {
        let Self {
            runtime,
            local,
            session,
        } = self;
        let session = session.as_mut().expect("the outside peer has not left");
        local.block_on(runtime, async {
            session.claim();
            while !session.is_holder() {
                let woken = session.next().await;
                let heard = matches!(woken, be_tool_cli::replica::Woken::Event(_));
                session
                    .handle(woken)
                    .await
                    .expect("the outside peer is still connected");
                if heard {
                    session.claim();
                }
            }
        });
    }

    fn add(&mut self, by: i64) {
        self.session().edit(Counter::add(by));
        let Self {
            runtime,
            local,
            session,
        } = self;
        let session = session.as_mut().expect("the outside peer has not left");
        local.block_on(runtime, session.settle());
    }

    fn show(&mut self, kind: Uuid, value: Option<Vec<u8>>) {
        self.session().show(kind, value);
        let Self {
            runtime,
            local,
            session,
        } = self;
        let session = session.as_mut().expect("the outside peer has not left");
        local.block_on(runtime, session.settle());
    }

    fn seal(&mut self) {
        let Self {
            runtime,
            local,
            session,
        } = self;
        let session = session.as_mut().expect("the outside peer has not left");
        local.block_on(runtime, session.seal());
    }

    fn block_on<F: Future>(&self, future: F) -> F::Output {
        self.local.block_on(&self.runtime, future)
    }

    fn leave(&mut self) {
        let session = self.session.take().expect("the outside peer has not left");
        self.local.block_on(&self.runtime, session.close());
    }

    fn until(&mut self, what: &str, ready: impl Fn(&Seen) -> bool) {
        let Self {
            runtime,
            local,
            session,
        } = self;
        let session = session.as_mut().expect("the outside peer has not left");
        local.block_on(runtime, async {
            loop {
                let seen = Seen {
                    count: session.content().map(|counter| counter.root().value()),
                    presence: session.presence().to_vec(),
                };
                if ready(&seen) {
                    return;
                }
                let woken = session.next().await;
                if let Err(error) = session.handle(woken).await {
                    panic!(
                        "the outside peer never {what}: {error}; it counted {:?}, with {:?}",
                        seen.count,
                        session.status()
                    );
                }
            }
        });
    }
}

/// Waits until the server's order holds an edit of `block` that no commit does, as `reader` reads
/// it: nothing here tells an edit the server ordered from one only this device keeps.
async fn ordered_by_the_server(
    reader: &be_block_client::Peer<be_block_store::MemoryStore>,
    block: Uuid,
) {
    let mut ordered = false;
    while !ordered {
        let read = reader.read_contents(&[(block, None)]).await;
        ordered = read.expect("the block reads").into_iter().any(|read| {
            let journal = read.journal.expect("the journal opens");
            journal.is_some_and(|journal| !journal.entries.is_empty())
        });
    }
}

/// Whether a request publishes a commit the server's journal starts from: a seal, or a merge.
fn seals_the_journal(method: be_wasm_ops::MethodId, args: &[u8]) -> bool {
    method == be_block_protocol::server::__args::SERVER_WRITE
        && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerWriteArgs>(args)
            .is_some_and(|written| {
                written.ops.iter().any(|op| {
                    matches!(
                        op,
                        be_block_protocol::Op::Publish {
                            journal: Some(_),
                            ..
                        }
                    )
                })
            })
}

fn count_of(block: Uuid) -> Option<i64> {
    let held = content(block)?;
    (held.content_type == CounterContent::CONTENT_TYPE)
        .then(|| CounterContent::decode(held.bytes()).ok())
        .flatten()
        .map(|counter| counter.root().value())
}

fn counted(shared: &Shared, block: Uuid) -> Option<i64> {
    let held = shared.blocks.get(&block)?;
    (held.content_type == CounterContent::CONTENT_TYPE)
        .then(|| CounterContent::decode(held.bytes()).ok())
        .flatten()
        .map(|counter| counter.root().value())
}

/// Runs `wait` (a flush, or a stop, made while the server is silent: stalled, or its requests
/// held) on a thread of its own, and once it waits on the worker's answer moves the stack's
/// clock past the moment that wait gives up (`FLUSH_TIMEOUT`), which a silent server never
/// answers before: what a real clock would reach, without waiting for it. The stack runs on a
/// manual or driven clock.
#[track_caller]
fn wait_out<T: Send + 'static>(wait: impl FnOnce() -> T + Send + 'static) -> T {
    let clock = with_stack(|stack| stack.clock.clone()).expect("the stack is running");
    assert!(!clock.is_real(), "only a test's clock can be moved on");
    let ended = with_shared(|shared| shared.answer_waits_ended).expect("the stack is running");
    let waiting = std::thread::spawn(wait);
    let until = crate::wait_until(
        "waiting on the worker's answer, or done",
        |shared| match shared.answer_waits.iter().max() {
            Some(until) => Some(Some(*until)),
            None => (shared.answer_waits_ended > ended).then_some(None),
        },
    );
    if let Some(until) = until
        && until > clock.now()
    {
        clock.advance(until - clock.now());
    }
    waiting.join().expect("the wait ran")
}

/// Moves the stack's manual clock on by a type's quiet interval, once the server answered the
/// ping the move before may have made due. The connection's limits run on the same clock and are
/// shorter (`PONG_WAIT`, `CONNECT_TIMEOUT`): a second move while a ping or a connect waits on a
/// server that answers in real time would give it up, and the stopped clock never reaches the
/// moment to reconnect.
#[track_caller]
fn pass_a_quiet_interval() {
    let clock = with_stack(|stack| stack.clock.clone()).expect("the stack is running");
    let mut due = crate::wait_until("connected, with a ping due", |shared| {
        shared
            .connected
            .then(|| shared.connection_due.clone())
            .flatten()
    });
    // A ping yet to go is due already, and one on its way is given `PONG_WAIT`, which is longer.
    let now = clock.now();
    runtime()
        .block_on(
            due.wait_for(|due| {
                *due > now && *due <= now + be_block_client::connection::PING_INTERVAL
            }),
        )
        .expect("the server answers the connection's pings");
    clock.advance(Duration::from_millis(be_sdk_type_guest::QUIET_INTERVAL));
}

/// Discards what is listed as not sent of `block`, for what it is listed for.
fn discard_listed(block: Uuid) {
    let mut listed = crate::unsent().into_iter();
    let listed = listed.find(|unsent| unsent.block == block);
    crate::discard_unsent(block, listed.and_then(|unsent| unsent.aside));
}

/// Damages the first operation of `block` that waits in the refs database kept in `directory`,
/// which makes the block (`creates`) or not: it ends before it says it does.
fn damage_waiting(directory: &std::path::Path, block: Uuid, creates: bool) {
    let database = rusqlite::Connection::open(directory.join(crate::REFS_FILE))
        .expect("the device's database opens");
    let (key, mut value): (Vec<u8>, Vec<u8>) = database
        .query_row(
            "SELECT key, value FROM refs WHERE kind = 8 AND instr(value, ?1) > 0
                ORDER BY key LIMIT 1",
            [block.as_bytes()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("something of it waits in the outbox");
    // After the block it is of, and whether it makes that where it does, come its field's key, its
    // length (a byte, or `0xfd` and two) and the operation, whose own length is what is damaged.
    let named = value.windows(16).position(|at| at == block.as_bytes());
    let length = named.expect("it names its block") + 17 + if creates { 2 } else { 0 };
    let of = if value[length] == 0xfd { 3 } else { 1 };
    let rest = u16::try_from(value.len() - length - of).expect("the operation is short");
    match of {
        1 => assert_eq!(u16::from(value[length]), rest),
        _ => assert_eq!(value[length + 1..length + 3], rest.to_le_bytes()),
    }
    value[length + of + 1..].fill(0xff);
    database
        .execute(
            "UPDATE refs SET value = ?1 WHERE kind = 8 AND key = ?2",
            rusqlite::params![value, key],
        )
        .expect("the row is damaged");
}

/// This device's refs database, as another program looks into it.
struct Disk(rusqlite::Connection);

impl Disk {
    fn of(harness: &Harness) -> Self {
        let path = harness.directory.join("objects/be-refs.sqlite3");
        Self(rusqlite::Connection::open(path).expect("the device's database opens"))
    }

    /// Another number each time after something was committed.
    fn commits(&self) -> i64 {
        self.0
            .pragma_query_value(None, "data_version", |row| row.get(0))
            .expect("the database is read")
    }

    /// Has every write fail as on a full disk, or not.
    fn full(&self, full: bool) {
        self.0
            .execute_batch(match full {
                true => {
                    "CREATE TRIGGER full BEFORE INSERT ON refs
                     BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END"
                }
                false => "DROP TRIGGER full",
            })
            .expect("the database is changed");
    }
}

/// Moves the clock on until all this device keeps is written.
fn written_down(harness: &Harness) {
    let peer = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("the stack has a peer");
    crate::wait_until("wrote what waited", |_| {
        harness.clock.advance(crate::worker::WRITTEN_AFTER);
        (!peer.any_waits()).then_some(())
    });
}

/// Puts the stack in the background, and answers whether that is done.
fn background() -> impl Fn() -> bool {
    let kept = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done = Arc::clone(&kept);
    backgrounded(move || done.store(true, std::sync::atomic::Ordering::SeqCst));
    move || kept.load(std::sync::atomic::Ordering::SeqCst)
}

/// Whether a request has the server keep a commit no head is on yet, as a restore's.
fn holds_objects(method: be_wasm_ops::MethodId, args: &[u8]) -> bool {
    method == be_block_protocol::server::__args::SERVER_WRITE
        && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerWriteArgs>(args)
            .is_some_and(|written| {
                (written.ops.iter())
                    .any(|op| matches!(op, be_block_protocol::Op::HoldObjects { .. }))
            })
}

/// Whether a request sends an open block's edits to the server, to order.
fn is_submission(method: be_wasm_ops::MethodId, args: &[u8]) -> bool {
    submits(method, args, |_| true)
}

/// Whether a request sends the server a replacement of what an open block holds, to order.
fn is_replacement(method: be_wasm_ops::MethodId, args: &[u8]) -> bool {
    submits(method, args, |submission| submission.barrier)
}

fn submits(
    method: be_wasm_ops::MethodId,
    args: &[u8],
    asked: impl Fn(&be_block_protocol::Submission) -> bool,
) -> bool {
    method == be_block_protocol::server::__args::SERVER_SEND
        && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerSendArgs>(args)
            .is_some_and(|sent| {
                matches!(
                    sent.target,
                    be_block_protocol::Target::Session {
                        kind: be_block_protocol::SessionSend::Ordered(submission),
                        ..
                    } if asked(&submission)
                )
            })
}

/// What becomes of an edit whose answer never came.
#[derive(Clone, Copy, Debug)]
enum Unanswered {
    /// The server never heard it.
    Lost,
    Taken,
    /// The server hears it once the device is back.
    Late,
}

impl Unanswered {
    const EACH: [Self; 3] = [Self::Lost, Self::Taken, Self::Late];

    /// Makes `edits` of open blocks, which go to the server, and loses the connection before it
    /// answers.
    fn cut_off(self, harness: &Harness, edits: impl FnOnce()) {
        self.cut_off_at(harness, is_submission, edits);
    }

    /// `cut_off`, the server answering all of `edits` up to the first request `asked` matches.
    fn cut_off_at(
        self,
        harness: &Harness,
        asked: fn(be_wasm_ops::MethodId, &[u8]) -> bool,
        edits: impl FnOnce(),
    ) {
        // An edit made before its block is in the session again goes as a seal.
        wait_until("joined the sessions", |shared| {
            shared.unsynced().is_empty()
                && (shared.blocks.keys()).all(|block| shared.joined.contains(block))
        });
        let relay = harness.relay();
        let mut sent = relay.count(asked);
        // From the edit on: what the block still had to say before it goes and is answered.
        relay.hold_requests_at(Arc::new(asked));
        edits();
        let went = async {
            let sent = sent.wait_for(|sent| *sent > 0);
            tokio::time::timeout(crate::WAIT_LIMIT, sent).await.is_ok()
        };
        assert!(
            runtime().block_on(went),
            "the edit never went to the server"
        );
        match self {
            Self::Lost => relay.offline(true),
            Self::Taken => {
                let held = relay.held();
                relay.hold_answers(true);
                relay.hold_requests(false);
                runtime().block_on(relay.held_beyond(held));
                relay.offline(true);
            }
            // The server has yet to hear that it went.
            Self::Late => harness.miss_a_ping(),
        }
        wait_until("noticed the server was gone", |shared| !shared.connected);
    }

    fn back(self, harness: &Harness) {
        harness.relay().offline(false);
        retry_now();
        wait_until("reached the server again", |shared| shared.connected);
        flush_and_send();
        if let Self::Late = self {
            harness.relay().hold_requests(false);
            flush_and_send();
        }
    }
}

/// What the counter `block` holds on another device that opens it, which has the server's word
/// alone.
fn count_elsewhere(harness: &Harness, block: Uuid) -> Option<i64> {
    let count = runtime().block_on(async {
        let peer = harness.outside_peer().await;
        peer.open::<CounterContent>(block).await
    });
    let count = count.expect("the counter opens from the server")?;
    Some(count.root().value())
}

/// What `block` holds on another device that opens it, which has the server's word alone.
fn text_elsewhere(harness: &Harness, block: Uuid) -> Option<String> {
    let text = runtime().block_on(async {
        let peer = harness.outside_peer().await;
        peer.open::<be_type_text::TextContent>(block).await
    });
    let text = text.expect("the text opens from the server")?;
    Some(be_type_text::TextBlock::text(&text))
}

/// Has the worker wait for a type module that hangs, asked for what `block` holds. It says nothing
/// from then on, so nothing tells the test that it does.
fn wait_on_a_hung_module(block: Uuid) {
    crate::types::hang(true);
    drop(files::plain_file(block));
    while with_shared(|shared| shared.progress.asking.is_empty()).unwrap_or_default() {
        std::thread::yield_now();
    }
}

/// Restores what `block` held at `commit` beside the test, as the page does (`spawn_request`).
fn restoring(
    block: Uuid,
    commit: be_block_commit::CommitId,
) -> std::thread::JoinHandle<Result<(), String>> {
    let restored = revisions::restore(block, *commit.hash().as_bytes());
    std::thread::spawn(|| runtime().block_on(restored))
}

/// A flush made while the server is silent (`wait_out`).
#[track_caller]
fn flush_while_silent() {
    wait_out(flush)
}

/// What ending the process now would lose, as the worker counts it for a flush (`send_flush`).
#[track_caller]
fn lost_now() -> u64 {
    let (done, answered) = std::sync::mpsc::channel();
    send_flush(move |unsaved| {
        let _ = done.send(unsaved);
    });
    crate::wait_for_answer(&answered, FLUSH_TIMEOUT).expect("the worker answers the flush")
}

/// Whether a version of the counter `block` listed in its history counts `count`.
fn a_version_holds(block: Uuid, count: i64) -> bool {
    let history = runtime().block_on(revisions::list(block));
    history
        .expect("history is listed")
        .into_iter()
        .any(|entry| {
            let shown = runtime()
                .block_on(revisions::preview(block, entry.commit))
                .expect("a kept version is shown");
            let shown = content(shown).expect("it has content");
            let counter = CounterContent::decode(shown.bytes()).unwrap();
            counter.root().value() == count
        })
}

#[track_caller]
fn wait_for_count(block: Uuid, expected: i64) {
    let last = std::cell::Cell::new(None);
    let waited = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::wait_until(&format!("counted {expected}"), |shared| {
            last.set(counted(shared, block));
            (last.get() == Some(expected)).then_some(())
        })
    }));
    if waited.is_err() {
        panic!("never counted {expected}: it last counted {:?}", last.get());
    }
}

fn ask_for(queries: Vec<Query>) {
    let owner = Owner::Editor(u64::MAX);
    let mut wanted = with_graph(|graph| graph.wanted(owner).to_vec()).unwrap_or_default();
    wanted.extend(queries);
    want(owner, wanted);
}

/// What `block`'s Join editors have yet to hear, once `ready` holds of how many there are.
fn channel_until(
    what: &str,
    block: Uuid,
    ready: impl Fn(usize) -> bool,
) -> Vec<be_sdk_api::blocks::ChannelEvent> {
    take_channel_events_until(what, block, |events| ready(events.len()))
}

#[track_caller]
fn wait_until(what: &str, ready: impl Fn(&Shared) -> bool) {
    crate::wait_until(what, |shared| ready(shared).then_some(()));
}

/// Adds `by` to `block`, which then counts `count`, and waits until this device keeps the edit.
/// It may be on the disk already: what waits to be written goes with any row written at once, such
/// as a key read before the test cut the server off.
#[track_caller]
fn add_kept<S: be_block_store::ObjectStore>(
    peer: &be_block_client::Peer<S>,
    block: Uuid,
    by: i64,
    count: i64,
) {
    let kept_through = || {
        let kept = peer.open_edits(block);
        kept.map_or(0, |(kept, _)| {
            kept.numbering.number(kept.edits.len() as u64)
        })
    };
    let before = kept_through();
    add(block, by);
    wait_for_count(block, count);
    wait_until("kept the edit", |_| kept_through() > before);
}

/// Makes `block`, blank and nowhere in the tree, for a test to open: opening one that is nowhere
/// makes nothing.
#[track_caller]
pub(crate) fn make(block: Uuid, content_type: Uuid) {
    make_in(block, content_type, be_block_graph::BlockParent::Detached);
}

/// Makes `block` in `parent`.
#[track_caller]
pub(crate) fn make_in(block: Uuid, content_type: Uuid, parent: be_block_graph::BlockParent) {
    let peer = crate::wait_until("has its peer", |shared| shared.peer.clone());
    runtime()
        .block_on(peer.create_block(
            block,
            content_type,
            parent,
            &be_block_content::BlockMetadata::default(),
            false,
        ))
        .expect("the block is made");
}

/// Whether the container's type made a child change (`change_child`), once it answers.
#[track_caller]
fn made(changed: Option<crate::ChildChanged>) -> bool {
    let changed = changed.expect("the container's type is known");
    let answer = crate::wait_until("the container's type answered the child change", |_| {
        changed.answer()
    });
    answer == crate::ChildAnswer::Made
}

pub(crate) fn add(block: Uuid, by: i64) {
    operate(block, CounterContent::encode_operation(&Counter::add(by)));
}

fn version_status(shared: &Shared, block: Uuid) -> Option<&be_sdk_api::VersionStatus> {
    shared.versions.get(&block).map(|state| &state.status)
}

fn settled(shared: &Shared, block: Uuid) -> bool {
    version_status(shared, block).is_some_and(|status| !status.busy)
        && checkout_state(shared, block).is_none_or(|state| !state.unwritten())
}

fn checkout_state(shared: &Shared, block: Uuid) -> Option<be_block_repository::Checkout> {
    let held = shared.blocks.get(&block)?;
    be_block_repository::CheckoutContent::decode(held.bytes())
        .ok()
        .map(|content| content.root())
}

/// The search index of the workspace `root`, once it is named.
fn index_named(shared: &Shared, root: Uuid) -> Option<Uuid> {
    use be_block_content::{SEARCH_INDEX, be_block_model::BlockRef};
    let BlockRef(index) = shared.graph.get(root)?.metadata.get(&SEARCH_INDEX)?;
    Some(index)
}

fn text_of(shared: &Shared, block: Uuid) -> Option<String> {
    let held = shared.blocks.get(&block)?;
    be_type_text::TextContent::decode(held.bytes())
        .ok()
        .map(|text| be_type_text::TextBlock::text(&text))
}

const TYPIST: u64 = 1 << 63 | 7;

fn type_text(block: Uuid, at: usize, text: &str) {
    let mut editor = Editor::<be_type_text::TextContent>::attach(block);
    type_into(&mut editor, at, text);
}

fn type_into(editor: &mut Editor<be_type_text::TextContent>, at: usize, text: &str) {
    editor.wait("was sent the text", |_| true);
    let edit = be_type_text::TextBlock::insert(editor.content(), TYPIST, at, text.as_bytes())
        .expect("there is somewhere to type");
    editor.operate(edit);
}

fn checkouts(shared: &Shared) -> Vec<Uuid> {
    let nodes = shared.graph.nodes();
    let checkouts = nodes
        .filter(|node| node.content_type == be_block_repository::CheckoutContent::CONTENT_TYPE);
    checkouts.map(|node| node.id).collect()
}

struct Versioned {
    folder: Uuid,
    note: Uuid,
    repository: Uuid,
    checkout: Uuid,
}

/// Shows a versioned block's status, as an editor watching it would, each block as its own
/// owner.
fn show_version(block: Uuid, content_type: Uuid) {
    want_versions(
        Owner::Editor(block.as_u64_pair().0),
        vec![(block, content_type)],
    );
}

fn start_versioning(text: &str) -> Versioned {
    start_versioning_in(be_block_graph::BlockParent::Root, text)
}

/// `start_versioning`, with all of it in `place`.
fn start_versioning_in(place: be_block_graph::BlockParent, text: &str) -> Versioned {
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(super::graph::Query::Roots)
    });
    let (folder, note, repository) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    ask_for(vec![
        Query::Roots,
        Query::Parents(folder),
        Query::Subtree(folder),
    ]);
    let mut listing = be_type_workspace::FolderContent::default();
    listing.apply(&be_type_workspace::Folder::default().add(note));
    // Made in parts, a node of which names the note, as content saved in nodes does (a model
    // document a replica published): a copy reads that reference through its checkout.
    let encoded = listing.encode();
    let parts = be_lib_parts::Part::Node {
        parts: vec![be_lib_parts::Part::Bytes(encoded.into())],
        references: vec![note],
    };
    create(
        folder,
        be_type_workspace::FolderContent::CONTENT_TYPE,
        place,
        be_block_content::BlockMetadata::named("Notes"),
        Some(be_lib_parts::WrittenContent::of(&parts).expect("the folder is written in parts")),
        false,
    );
    create(
        note,
        be_type_text::TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(folder),
        be_block_content::BlockMetadata::named("Note"),
        Some(be_type_text::TextBlock::of(text).written()),
        false,
    );
    create(
        repository,
        be_block_repository::RepositoryContent::CONTENT_TYPE,
        place,
        be_block_content::BlockMetadata::named("History"),
        Some(be_block_repository::RepositoryContent::default().written()),
        false,
    );
    if let be_block_graph::BlockParent::Block(place) = place {
        let of = be_type_workspace::WorkspaceContent::CONTENT_TYPE;
        for block in [folder, repository] {
            let listing = be_block_content::ChildChange::Add(block);
            assert!(made(change_child(place, of, listing)));
        }
    }
    show_version(
        repository,
        be_block_repository::RepositoryContent::CONTENT_TYPE,
    );
    version(
        repository,
        be_sdk_api::VersionCommand::Adopt { block_id: folder },
    );
    wait_until("versioned the folder", |shared| {
        settled(shared, repository)
            && version_status(shared, repository).is_some_and(|status| !status.branches.is_empty())
    });
    let checkout = node(folder)
        .and_then(|node| node.parent?.block())
        .expect("the folder moved into its checkout");
    Versioned {
        folder,
        note,
        repository,
        checkout,
    }
}

/// Has version control do `command` with `block`, whose status is shown, and answers why it did
/// not, if so.
fn version_done(block: Uuid, command: be_sdk_api::VersionCommand) -> Option<String> {
    version(block, command);
    flush();
    crate::wait_until("ended the version command", |shared| {
        version_status(shared, block)
            .filter(|status| !status.busy)
            .map(|status| status.error.clone())
    })
}

/// `start_versioning` of a note open here, its checkout on the branch `draft` made of the main one.
fn start_on_a_branch(text: &str) -> Versioned {
    let versioned = start_versioning(text);
    show_version(
        versioned.checkout,
        be_block_repository::CheckoutContent::CONTENT_TYPE,
    );
    open(versioned.note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| {
        text_of(shared, versioned.note).is_some() && settled(shared, versioned.checkout)
    });
    let name = "draft".to_owned();
    let branched = be_sdk_api::VersionCommand::CreateBranch { name };
    assert_eq!(version_done(versioned.checkout, branched), None);
    flush_and_send();
    versioned
}

/// Closes `block`, and waits until it is no longer shown.
fn close_away(block: Uuid) {
    close(block);
    wait_until("closed it", |shared| !shared.blocks.contains_key(&block));
}

fn finish_as(description: &str) -> be_sdk_api::VersionCommand {
    let description = description.to_owned();
    be_sdk_api::VersionCommand::Finish { description }
}

fn switch_to(branch: &str) -> be_sdk_api::VersionCommand {
    let branch = branch.to_owned();
    be_sdk_api::VersionCommand::Switch { branch }
}

fn second_checkout(versioned: &Versioned) -> Uuid {
    version(
        versioned.repository,
        be_sdk_api::VersionCommand::NewCheckout {
            branch: be_block_repository::MAIN_BRANCH.to_owned(),
        },
    );
    wait_until("made a second checkout", |shared| {
        settled(shared, versioned.repository) && checkouts(shared).len() == 2
    });
    let second = with_shared(checkouts)
        .unwrap_or_default()
        .into_iter()
        .find(|checkout| *checkout != versioned.checkout)
        .expect("a second checkout exists");
    ask_for(vec![Query::Subtree(second)]);
    let copied = copy_of(versioned.note, second);
    wait_until("listed the second checkout", |shared| {
        shared.graph.get(copied).is_some()
    });
    assert_eq!(
        with_shared(|shared| version_status(shared, versioned.repository)
            .and_then(|status| status.error.clone())),
        Some(None)
    );
    second
}

fn copy_of(block: Uuid, checkout: Uuid) -> Uuid {
    be_block_repository::masked(block, be_block_repository::scope_mask(checkout))
}

pub(crate) fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts")
}

struct Someone {
    session: crate::accounts::Session,
    phrase: be_block_keys::RecoveryPhrase,
}

impl Someone {
    fn register(data: &std::path::Path, _url: &str, email: &str, name: &str) -> Self {
        let (profile, token) = runtime()
            .block_on(
                be_server::ServerStore::open(data)
                    .unwrap()
                    .register(email, name),
            )
            .unwrap();
        let session = crate::accounts::Session {
            account: profile.account,
            email: profile.email,
            display_name: profile.display_name,
            token,
        };
        Self {
            session,
            phrase: be_block_keys::RecoveryPhrase::generate(),
        }
    }

    fn me(&self) -> crate::accounts::Me {
        crate::accounts::Me {
            account: self.session.account,
            identity: self.phrase.secret().to_bytes(),
            display_name: self.session.display_name.clone(),
            email: self.session.email.clone(),
        }
    }

    /// This account's own device, signed in to the same server as the one of `harness`.
    fn config(&self, harness: &Harness, organization: Uuid) -> Config {
        Config {
            token: self.session.token.clone(),
            account: self.session.account,
            organization,
            identity: self.phrase.secret().to_bytes(),
            display_name: self.session.display_name.clone(),
            email: self.session.email.clone(),
            ..harness.config(harness.directory.join("someone"))
        }
    }

    async fn peer(
        &self,
        url: &str,
        organization: Uuid,
    ) -> std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>> {
        self.peer_keeping(url, organization, be_block_client::RefsDb::memory())
            .await
    }

    /// A peer that keeps what it learns in `refs`, as a device's refs database.
    async fn peer_keeping(
        &self,
        url: &str,
        organization: Uuid,
        refs: be_block_client::RefsDb,
    ) -> std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>> {
        let peer = be_block_client::Peer::connect(
            be_block_client::PeerConfig::new(
                crate::accounts::socket_url(url),
                self.phrase.secret(),
                be_block_client::Credentials::Token(self.session.token.clone()),
            )
            .organization(Some(organization))
            .refs(refs),
            be_block_store::MemoryStore::new(),
        )
        .await
        .expect("the account opens the organization");
        std::sync::Arc::new(peer)
    }
}

impl Harness {
    /// Renames a table of the server's store, which then fails what needs it, or back.
    fn rename_table(&self, from: &str, to: &str) {
        rusqlite::Connection::open(self.server.directory().join("metadata.sqlite"))
            .and_then(|database| {
                database.busy_timeout(Duration::from_secs(10))?;
                database.execute_batch(&format!("ALTER TABLE {from} RENAME TO {to}"))
            })
            .expect("the table is renamed");
    }

    fn connect_personal(&self) -> Uuid {
        let personal = self.personal();
        self.start_in(personal);
        personal
    }

    /// Starts the stack in `organization` (the personal one), from what it kept before.
    fn start_in(&self, personal: Uuid) {
        start(Config {
            organization: personal,
            ..self.config(self.directory.join("personal"))
        });
        wait_until("loaded the graph", |shared| {
            shared.graph.ready(super::graph::Query::Roots)
        });
    }
}

fn made_link(offer: Option<(Uuid, be_block_graph::Access)>) -> be_block_keys::InviteCode {
    let link = runtime()
        .block_on(make_contact_link(offer))
        .expect("the link was made");
    crate::invite_link::InviteLink::parse_contact(&link)
        .expect("the link parses")
        .code
}

fn written(block: Uuid, text: &str) {
    create(
        block,
        be_type_text::TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Plan"),
        Some(be_type_text::TextBlock::of(text).written()),
        false,
    );
    flush_and_send();
}

async fn read_text(
    peer: &be_block_client::Peer<be_block_store::MemoryStore>,
    block: Uuid,
) -> String {
    let text = peer
        .open::<be_type_text::TextContent>(block)
        .await
        .expect("the block opens with the keys it was given")
        .expect("the block has content");
    be_type_text::TextBlock::text(&text)
}

struct Device {
    runtime: tokio::runtime::Runtime,
    refs: be_block_client::RefsDb,
    store: be_block_store::MemoryStore,
    account: Uuid,
    url: String,
    config: Box<dyn Fn() -> be_block_client::PeerConfig>,
    peer: std::cell::RefCell<std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>>>,
    /// The cap its batches' compaction merges under (`search::write`).
    merge_bytes: std::cell::Cell<u64>,
}

impl Device {
    /// Appends a message to `chat` for each of `bodies`, which the server takes.
    fn say(&self, chat: Uuid, bodies: impl IntoIterator<Item = String>) {
        let peer = std::sync::Arc::clone(&self.peer.borrow());
        for body in bodies {
            let said = chat_message(&body);
            let appended = peer.append(chat, "be3.chat", &said, Default::default());
            let appended = self.runtime.block_on(appended);
            assert!(
                matches!(appended, Ok(be_block_client::Appended::Logged { .. })),
                "the server took {body}: {appended:?}"
            );
        }
    }

    fn online(harness: &Harness) -> Self {
        Self::at(harness, harness.config(PathBuf::new()).socket_url())
    }

    /// Connects straight to the server, past the harness's relay: taking the relay offline
    /// keeps the stack offline and this device online.
    fn past_the_relay(harness: &Harness) -> Self {
        let mut config = harness.config(PathBuf::new());
        config.server_url = harness.url.clone();
        Self::at(harness, config.socket_url())
    }

    fn at(harness: &Harness, url: String) -> Self {
        let runtime = runtime();
        let refs = be_block_client::RefsDb::memory();
        let store = be_block_store::MemoryStore::new();
        let (identity, token, organization) = (
            harness.identity(),
            harness.token.clone(),
            harness.organization,
        );
        let config = {
            let url = url.clone();
            move || {
                be_block_client::PeerConfig::new(
                    url.clone(),
                    be_block_keys::RecoverySecret::from_bytes(identity),
                    be_block_client::Credentials::Token(token.clone()),
                )
                .organization(Some(organization))
            }
        };
        let peer = runtime
            .block_on(be_block_client::Peer::connect(
                config().refs(refs.clone()),
                store.clone(),
            ))
            .expect("the other device signs in");
        Self {
            runtime,
            refs,
            store,
            account: harness.account,
            url,
            config: Box::new(config),
            peer: std::cell::RefCell::new(std::sync::Arc::new(peer)),
            merge_bytes: std::cell::Cell::new(be_block_search_index::MERGE_BYTES),
        }
    }

    fn read(&self, block: Uuid) -> String {
        let peer = std::sync::Arc::clone(&self.peer.borrow());
        self.runtime.block_on(read_text(&peer, block))
    }

    /// Makes a workspace with its search index and publishes both: the workspace and the index.
    fn index_workspace(&self) -> (Uuid, Uuid) {
        let peer = std::sync::Arc::clone(&self.peer.borrow());
        let (workspace, index) = (Uuid::new_v4(), Uuid::new_v4());
        self.runtime.block_on(async {
            peer.create_with_id::<be_type_workspace::WorkspaceContent>(
                workspace,
                be_block_graph::BlockParent::Root,
            )
            .await
            .expect("the other device makes a workspace");
            crate::search::make_index(peer.as_ref(), workspace, index)
                .await
                .expect("the other device makes its index");
            peer.define(workspace, |metadata| {
                metadata.insert(
                    &be_block_content::SEARCH_INDEX,
                    &be_block_content::be_block_model::BlockRef(index),
                );
            })
            .await
            .expect("the other device names the index");
            peer.drain(|_| false)
                .await
                .expect("the other device publishes the index");
        });
        (workspace, index)
    }

    /// Publishes `bytes` as what `block` holds, again where another device saved it meanwhile.
    fn overwrite(&self, block: Uuid, content_type: Uuid, bytes: Vec<u8>) {
        use be_block_client::Saved;
        let peer = std::sync::Arc::clone(&self.peer.borrow());
        self.runtime.block_on(async {
            loop {
                let head = peer.remote_head(block).await.expect("the server answers");
                let write = be_block_client::Write::encoded(content_type, bytes.clone(), head);
                match peer.write(block, write).await {
                    Ok(Saved::Published(_)) => return,
                    Ok(Saved::Rejected { .. }) => {}
                    saved => panic!("the other device did not write it: {saved:?}"),
                }
            }
        });
    }

    /// Makes a note under `workspace` and indexes it in `index`, as the device that edits it
    /// does, and publishes both.
    fn index_note(&self, workspace: Uuid, index: Uuid, text: &str) -> Uuid {
        let peer = std::sync::Arc::clone(&self.peer.borrow());
        self.runtime.block_on(async {
            let block = Uuid::new_v4();
            peer.create_with_id::<be_type_text::TextContent>(
                block,
                be_block_graph::BlockParent::Block(workspace),
            )
            .await
            .expect("the other device makes a note");
            let saved = peer
                .save(block, &be_type_text::TextBlock::of(text), None)
                .await
                .expect("the other device saves it");
            let head = saved.published().expect("the note is published");
            let commit = peer.load_reached(head).await.expect("its commit loads");
            let batch = be_lib_search::Batch {
                put: vec![be_lib_search::Put {
                    doc: be_lib_search::DocId {
                        block: block.as_bytes().to_vec(),
                        key: String::new(),
                    },
                    commit: be_lib_search::Commit {
                        time: commit.time,
                        id: *head.hash().as_bytes(),
                    },
                    source: None,
                    text: Some(be_lib_search::Text {
                        name: "Note".to_owned(),
                        body: text.to_owned(),
                    }),
                    partial: false,
                }],
                ..be_lib_search::Batch::default()
            };
            // A host merges a batch that met another device's on the server (`merge_diverged`);
            // this device, which runs no types, takes its own back and writes it again on the
            // server's head instead.
            loop {
                let before = peer.local_head(index);
                assert_eq!(
                    crate::search::write(
                        peer.as_ref(),
                        index,
                        batch.clone(),
                        self.merge_bytes.get(),
                    )
                    .await,
                    Ok(Some(Vec::new())),
                    "the other device indexes its note"
                );
                let drained = peer
                    .drain(|_| false)
                    .await
                    .expect("the other device publishes its batch");
                let diverged = drained.iter().find_map(|outcome| match outcome {
                    be_block_client::Drained::Diverged { block, local, .. } if *block == index => {
                        Some(*local)
                    }
                    _ => None,
                });
                let Some(local) = diverged else {
                    break;
                };
                peer.withdraw(index, local, before)
                    .expect("the other device takes its batch back");
            }
            assert!(
                peer.pending_commits(index).is_empty(),
                "the other device's batch is on the server"
            );
            block
        })
    }

    fn save_offline(&self, block: Uuid, text: &str) {
        let offline = be_block_client::Peer::cached(
            (self.config)().refs(self.refs.clone()),
            self.account,
            self.store.clone(),
        )
        .expect("the other device starts from what it saved");
        let base = offline.local_head(block);
        let saved =
            self.runtime
                .block_on(offline.save(block, &be_type_text::TextBlock::of(text), base));
        assert!(
            matches!(saved, Ok(be_block_client::Saved::Kept(_))),
            "the other device saved while it was meant to be offline: {saved:?}"
        );
        assert_ne!(offline.local_head(block), base, "the edit was not kept");
        *self.peer.borrow_mut() = std::sync::Arc::new(offline);
    }

    fn reconnect(&self, harness: &Harness) {
        let peer = std::sync::Arc::clone(&self.peer.borrow());
        let token = harness.token.clone();
        let drained = self.runtime.block_on(async {
            let (connection, signed_in) = be_block_client::Connection::connect(
                &self.url,
                &be_block_client::Clock::real(),
                &be_block_client::Credentials::Token(token),
            )
            .await
            .expect("the other device reaches the server again and signs in");
            peer.attach(connection, signed_in.token.0)
                .await
                .expect("the other device opens the workspace again");
            peer.drain(|_| false)
                .await
                .expect("the other device sends what waited")
        });
        assert!(
            drained
                .iter()
                .all(|outcome| matches!(outcome, be_block_client::Drained::Published { .. })),
            "the other device could not send what it wrote offline: {drained:?}"
        );
    }
}

/// A Web Push service on loopback that takes every push the server sends and answers it
/// delivered: which endpoint each went to, how urgent the server said it was, and its body.
struct PushService {
    url: String,
    pushes: std::sync::mpsc::Receiver<Pushed>,
}

struct Pushed {
    to: String,
    urgency: String,
    body: Vec<u8>,
}

/// Every member's device key: the generator of P-256, whose private key is 1, so the secret a
/// push agrees on with it is the x coordinate of the push's own sender key.
const DEVICE_KEY: [u8; 65] = [
    0x04, 0x6b, 0x17, 0xd1, 0xf2, 0xe1, 0x2c, 0x42, 0x47, 0xf8, 0xbc, 0xe6, 0xe5, 0x63, 0xa4, 0x40,
    0xf2, 0x77, 0x03, 0x7d, 0x81, 0x2d, 0xeb, 0x33, 0xa0, 0xf4, 0xa1, 0x39, 0x45, 0xd8, 0x98, 0xc2,
    0x96, 0x4f, 0xe3, 0x42, 0xe2, 0xfe, 0x1a, 0x7f, 0x9b, 0x8e, 0xe7, 0xeb, 0x4a, 0x7c, 0x0f, 0x9e,
    0x16, 0x2b, 0xce, 0x33, 0x57, 0x6b, 0x31, 0x5e, 0xce, 0xcb, 0xb6, 0x40, 0x68, 0x37, 0xbf, 0x51,
    0xf5,
];
const DEVICE_AUTH: [u8; 16] = [7; 16];

impl PushService {
    fn start() -> Self {
        let listener =
            std::net::TcpListener::bind("127.0.0.1:0").expect("the push service listens");
        let url = format!(
            "http://{}",
            listener
                .local_addr()
                .expect("the push service has an address")
        );
        let (sender, pushes) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                if let Some(push) = read_push(&mut stream) {
                    let _ = std::io::Write::write_all(
                        &mut stream,
                        b"HTTP/1.1 201 Created\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                    );
                    if sender.send(push).is_err() {
                        return;
                    }
                }
            }
        });
        Self { url, pushes }
    }

    /// The endpoint of the member called `name`.
    fn endpoint(&self, name: &str) -> be_block_protocol::PushEndpoint {
        be_block_protocol::PushEndpoint {
            service: be_block_protocol::PushService::WebPush,
            address: format!("{}/{name}", self.url),
            p256dh: DEVICE_KEY.to_vec(),
            auth: DEVICE_AUTH.to_vec(),
        }
    }

    fn next(&self) -> Pushed {
        self.pushes
            .recv_timeout(Duration::from_secs(60))
            .expect("a push arrived")
    }
}

/// Reads one request: its path, less the leading slash, its `urgency` header and its body.
fn read_push(stream: &mut std::net::TcpStream) -> Option<Pushed> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    let end = loop {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..read]);
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break end + 4;
        }
    };
    let head = String::from_utf8_lossy(&bytes[..end]).into_owned();
    let to = head
        .lines()
        .next()?
        .split(' ')
        .nth(1)?
        .trim_start_matches('/')
        .to_owned();
    let header = |name: &str| {
        head.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name)
                .then(|| value.trim().to_owned())
        })
    };
    let length: usize = header("content-length")?.parse().ok()?;
    while bytes.len() < end + length {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..read]);
    }
    Some(Pushed {
        to,
        urgency: header("urgency").unwrap_or_default(),
        body: bytes[end..end + length].to_vec(),
    })
}

/// A chat in this account's personal organization that `away` (notified of every message) and
/// the `others` can see, opened from an earlier message by each, and the push service their
/// devices take pushes at, each at its name. Every member but the ones `others` keeps connected
/// is signed out, so the server pushes to them.
struct ChatRoom {
    block: Uuid,
    personal: Uuid,
    me: Uuid,
    members: Vec<(&'static str, Uuid)>,
    /// `away`, signed out, whose peer still holds the chat's key to open what pushes carry.
    reader: Member,
    /// The members others kept connected, by name.
    connected: Vec<(&'static str, Member)>,
    pushes: PushService,
}

/// A member of a chat besides `away`: its name, the mode it sets, if any, and whether it stays
/// connected.
type Other = (&'static str, Option<be_block_protocol::NotifyMode>, bool);

impl ChatRoom {
    fn start(harness: &Harness, others: &[Other]) -> Self {
        let pushes = PushService::start();
        let personal = harness.connect_personal();
        let block = Uuid::new_v4();
        let mut joined = Vec::new();
        for (name, mode, connected) in [("away", None, false)].iter().chain(others) {
            let member = Member::join(harness, personal, &format!("{name}@example.com"), name);
            joined.push((*name, *mode, *connected, member));
        }
        create(
            block,
            be_type_chat::ChatContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named("Lunch"),
            Some(be_type_chat::ChatContent::default().written()),
            false,
        );
        flush();
        let mut members = Vec::new();
        let mut reader = None;
        let mut kept = Vec::new();
        for (name, mode, connected, member) in joined {
            // Each says hello in the chat's log, from its own device.
            member.may_edit(block);
            member.says(block, &format!("{name} is in"));
            member.takes_pushes(&pushes, name);
            if let Some(mode) = mode {
                member.mode(block, mode);
            }
            members.push((name, member.account()));
            match (name, connected) {
                ("away", _) => {
                    member.reads(block);
                    member.signs_out();
                    reader = Some(member);
                }
                (_, true) => kept.push((name, member)),
                (_, false) => member.signs_out(),
            }
        }
        let room = Self {
            block,
            personal,
            me: harness.account,
            members,
            reader: reader.expect("away joined"),
            connected: kept,
            pushes,
        };
        // This device reads the chat's log while online, which keeps what it read for an
        // editor opened offline.
        drop(room.editor());
        room
    }

    /// Starts the host again after `stop`, from what it kept.
    fn restart(&self, harness: &Harness) {
        harness.start_in(self.personal);
    }

    /// The connected member `name`.
    fn member(&self, name: &str) -> &Member {
        self.connected
            .iter()
            .find(|(member, _)| *member == name)
            .map(|(_, member)| member)
            .expect("the member stays connected")
    }

    /// Another chat, named `name`, that the connected members may edit, where `from` said
    /// `body`.
    fn another(&self, name: &str, from: &str, body: &str) -> Uuid {
        let block = Uuid::new_v4();
        create(
            block,
            be_type_chat::ChatContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named(name),
            Some(be_type_chat::ChatContent::default().written()),
            false,
        );
        flush();
        for (_, member) in &self.connected {
            member.may_edit(block);
        }
        self.member(from).says(block, body);
        block
    }

    fn account(&self, name: &str) -> Uuid {
        self.members
            .iter()
            .find(|(member, _)| *member == name)
            .map(|(_, account)| *account)
            .expect("the chat has the member")
    }

    /// The chat's editor, which reads the chat's log as the chat app does.
    fn editor(&self) -> Editor<be_type_chat::ChatContent> {
        let mut editor = Editor::attach_as(self.block, "be3.chat");
        editor.wait("was sent the chat", |_| true);
        let (_, read) = editor.mirror.read_log(Some(0), 100);
        editor.send(read);
        editor.until("read the chat's log", |editor| {
            editor.messages().len() >= self.members.len()
        });
        editor
    }

    /// Sends `body` from this account, replying to `to`'s first message when given, which it
    /// mentions, as the chat app does.
    fn send(&self, editor: &mut Editor<be_type_chat::ChatContent>, body: &str, to: Option<Uuid>) {
        let quoted = to.and_then(|author| {
            be_type_chat::ChatLog::of(editor.mirror.log())
                .messages()
                .find(|shown| shown.author == author)
                .map(|shown| shown.seq)
        });
        let message = be_type_chat::ChatEntry::Message {
            time: be_block_commit::now_milliseconds(),
            body: body.to_owned(),
            reply_to: quoted,
            attachments: Vec::new(),
        };
        let along = be_block_content::Along {
            announcement: message
                .announcement(Uuid::new_v4().to_string(), to.into_iter().collect()),
            redacts: None,
        };
        let (_, append) = editor.mirror.append(message.encode(), along);
        editor.send(append);
    }

    /// The next push: whom it went to, its urgency and the text it carries, opened as the
    /// member's device opens it.
    fn next(&self) -> (String, String, String) {
        let pushed = self.pushes.next();
        let sender =
            be_lib_web_push::sender_key(&pushed.body).expect("a push names its sender key");
        let secret = &sender[1..33];
        let plain = be_lib_web_push::open(secret, &DEVICE_KEY, &DEVICE_AUTH, &pushed.body)
            .expect("the push decrypts with the device's keys");
        let message =
            be_block_protocol::PushMessage::decode(&plain).expect("a push carries a push message");
        assert_eq!((message.block, message.sender), (self.block, self.me));
        let opened = self
            .reader
            .peer
            .open_notification(&message)
            .expect("the notification opens with the chat's key");
        (pushed.to, pushed.urgency, opened.text)
    }

    /// The next push goes to `away` and says `text`, not urgently: it mentions nobody.
    fn told_away(&self, text: &str) {
        assert_eq!(
            self.next(),
            ("away".to_owned(), "normal".to_owned(), text.to_owned())
        );
    }

    /// Replies to `away`'s message, which tells them urgently, and checks that the next push
    /// they get is that one alone: an earlier message told again would come first, or fold
    /// into it as "2 new messages".
    fn told_nothing_more(&self, editor: &mut Editor<be_type_chat::ChatContent>) {
        self.send(editor, "See you there", Some(self.account("away")));
        assert_eq!(
            self.next(),
            (
                "away".to_owned(),
                "high".to_owned(),
                "See you there".to_owned()
            ),
            "an earlier message told away again"
        );
    }
}

/// Another account, a contact of this one in its personal organization, with the runtime its
/// connection runs on.
struct Member {
    someone: Someone,
    device: testing::Member,
}

impl std::ops::Deref for Member {
    type Target = testing::Member;

    fn deref(&self) -> &Self::Target {
        &self.device
    }
}

impl Member {
    fn join(harness: &Harness, personal: Uuid, email: &str, name: &str) -> Self {
        Self::join_keeping(
            harness,
            personal,
            email,
            name,
            be_block_client::RefsDb::memory(),
        )
    }

    /// Joins with a peer that keeps what it learns in `refs`.
    fn join_keeping(
        harness: &Harness,
        personal: Uuid,
        email: &str,
        name: &str,
        refs: be_block_client::RefsDb,
    ) -> Self {
        let someone = Someone::register(harness.server.directory(), &harness.url, email, name);
        let code = made_link(None);
        let runtime = runtime();
        let peer = runtime.block_on(someone.peer_keeping(&harness.url, personal, refs));
        runtime
            .block_on(be_block_client::contacts::open_link(
                &peer.connection(),
                &code,
                be_block_client::contacts::Expected::Contact,
            ))
            .expect("the member opens the link");
        runtime
            .block_on(be_block_client::contacts::accept_link(
                &peer.connection(),
                &someone.phrase.secret(),
                &someone.me().card(),
                &code,
                be_block_client::contacts::Expected::Contact,
                &Default::default(),
            ))
            .expect("the member accepts");
        let account = someone.session.account;
        wait_until("confirmed the member as a contact", |shared| {
            shared
                .contacts
                .iter()
                .any(|contact| contact.account == account && contact.record.is_some())
        });
        Self {
            someone,
            device: testing::Member {
                account,
                runtime,
                peer,
            },
        }
    }

    /// Gets Edit on the block and reads it, which leaves its key with the member's peer.
    fn may_edit(&self, block: Uuid) {
        drop(set_access(
            block,
            self.account(),
            be_block_graph::Access::Edit,
        ));
        flush_and_send();
        assert_eq!(status().error, None);
        self.reads(block);
    }

    /// Appends a chat message saying `body` to the block's log, from the member's device.
    fn says(&self, block: Uuid, body: &str) {
        let message = be_type_chat::ChatEntry::Message {
            time: be_block_commit::now_milliseconds(),
            body: body.to_owned(),
            reply_to: None,
            attachments: Vec::new(),
        };
        self.runtime
            .block_on(self.peer.append(
                block,
                "be3.chat",
                &message.encode(),
                be_block_content::Along::default(),
            ))
            .expect("the member says hello");
    }

    fn may_view(&self, block: Uuid) {
        drop(set_access(
            block,
            self.account(),
            be_block_graph::Access::View,
        ));
        flush_and_send();
        assert_eq!(status().error, None);
    }

    /// Reads the block, which leaves its key with the member's peer.
    fn reads(&self, block: Uuid) {
        self.runtime
            .block_on(self.peer.open::<be_type_chat::ChatContent>(block))
            .expect("the member opens the chat")
            .expect("the chat has content");
    }

    fn takes_pushes(&self, pushes: &PushService, name: &str) {
        self.runtime
            .block_on(self.peer.register_endpoint(pushes.endpoint(name)))
            .expect("the member registers a push endpoint");
    }

    fn mode(&self, block: Uuid, mode: be_block_protocol::NotifyMode) {
        self.runtime
            .block_on(self.peer.set_mute(block, mode))
            .expect("the member sets its mode");
    }

    /// Signs out, which the server counts as not connected before it answers.
    fn signs_out(&self) {
        self.runtime
            .block_on(be_block_protocol::write::<(), _>(
                &self.peer.connection(),
                None,
                be_block_protocol::Op::RevokeToken(None),
            ))
            .expect("the logout is answered")
            .expect("the member signs out");
    }
}

/// Someone else in the personal space, who took this account as a contact: their peer, and this
/// account's keys to share with.
struct Sharer {
    someone: Someone,
    peer: std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>>,
    runtime: tokio::runtime::Runtime,
    public: be_block_keys::PublicIdentity,
}

fn sharer(harness: &Harness) -> Sharer {
    let sharer = Someone::register(
        harness.server.directory(),
        &harness.url,
        "sharer@example.com",
        "Sharer",
    );
    let personal = harness.connect_personal();
    let code = made_link(None);
    let runtime = runtime();
    let peer = runtime.block_on(sharer.peer(&harness.url, personal));
    runtime
        .block_on(be_block_client::contacts::accept_link(
            &peer.connection(),
            &sharer.phrase.secret(),
            &sharer.me().card(),
            &code,
            be_block_client::contacts::Expected::Contact,
            &Default::default(),
        ))
        .expect("the sharer accepts the link");
    runtime
        .block_on(peer.refresh_contacts())
        .expect("the sharer lists its contacts");
    let public = peer
        .verified_identity(harness.account)
        .expect("the sharer verified this account through the link");
    Sharer {
        someone: sharer,
        peer,
        runtime,
        public,
    }
}

/// A folder someone else shares with this account to edit, which lies in one of theirs that this
/// account can't see.
fn folder_in_one_not_seen(harness: &Harness) -> Uuid {
    folder_shared_by(&sharer(harness), harness.account)
}

fn folder_shared_by(sharer: &Sharer, account: Uuid) -> Uuid {
    let Sharer {
        peer,
        runtime,
        public,
        ..
    } = sharer;
    let folder = runtime.block_on(async {
        let above = be_block_graph::BlockParent::Root;
        let above = peer
            .create::<be_type_workspace::WorkspaceContent>(above)
            .await;
        let above = be_block_graph::BlockParent::Block(above.expect("the folder above is made"));
        let folder = peer
            .create::<be_type_workspace::WorkspaceContent>(above)
            .await;
        let folder = folder.expect("the folder is made");
        let access = be_block_graph::Access::Edit;
        let shared = peer.share(folder, account, access, public).await;
        shared.expect("the folder is shared");
        folder
    });
    ask_for(vec![Query::Roots, Query::Shared, Query::Subtree(folder)]);
    crate::wait_until("heard of the folder and has its key", move |held| {
        let node = held.graph.get(folder)?;
        (node.access.can_edit() && !node.locked && held.waiting == 0).then_some(())
    });
    folder
}

/// A workspace `Someone` made and shares with this account to edit, listed here.
struct SharedWorkspace {
    peer: std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>>,
    runtime: tokio::runtime::Runtime,
    account: Uuid,
    block: Uuid,
}

impl SharedWorkspace {
    /// With `indexed`, this device makes the workspace an index as it would; without, it makes
    /// none until `search.off` is cleared.
    fn new(harness: &Harness, indexed: bool) -> Self {
        let Sharer {
            peer,
            runtime,
            public,
            ..
        } = sharer(harness);
        with_shared_mut(|shared| shared.search.off = !indexed);
        let block = runtime.block_on(async {
            let block = peer
                .create::<be_type_workspace::WorkspaceContent>(be_block_graph::BlockParent::Root)
                .await
                .expect("the sharer makes a workspace");
            peer.share(
                block,
                harness.account,
                be_block_graph::Access::Edit,
                &public,
            )
            .await
            .expect("the sharer shares it");
            block
        });
        ask_for(vec![Query::Roots, Query::Shared]);
        let shared = Self {
            peer,
            runtime,
            account: harness.account,
            block,
        };
        shared.heard(be_block_graph::Access::Edit);
        shared
    }

    /// The sharer changes what this account may do with it.
    fn grant(&self, access: be_block_graph::Access) {
        self.runtime
            .block_on(self.peer.grant(self.block, self.account, access))
            .expect("the sharer changes what this account may do");
    }

    /// Waits until this device heard that it may do `access` with it, and has its keys.
    fn heard(&self, access: be_block_graph::Access) {
        let block = self.block;
        crate::wait_until("heard what it may do with the workspace", move |held| {
            let node = held.graph.get(block)?;
            (node.access == access && !node.locked && held.waiting == 0).then_some(())
        });
    }
}

/// A counter `Someone` made and shares with this account to edit, open here: their peer, the
/// runtime it runs in, and the block.
fn shared_counter(
    harness: &Harness,
) -> (
    std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>>,
    tokio::runtime::Runtime,
    Uuid,
) {
    let Sharer {
        peer,
        runtime,
        public,
        ..
    } = sharer(harness);
    let block = runtime.block_on(async {
        let block = peer
            .create::<CounterContent>(be_block_graph::BlockParent::Root)
            .await
            .unwrap();
        peer.share(
            block,
            harness.account,
            be_block_graph::Access::Edit,
            &public,
        )
        .await
        .unwrap();
        block
    });
    ask_for(vec![Query::Shared]);
    wait_until("listed the shared block", |held| {
        held.graph
            .get(block)
            .is_some_and(|node| node.access.can_edit())
    });
    open(block, CounterContent::CONTENT_TYPE);
    (peer, runtime, block)
}

/// The apps' names of the blocks the tests of the table of names make, which it finds.
const NAMED_TYPES: [(&str, &str); 1] = [(
    "named.json",
    r#"{"id": "test.named", "name": "Named", "version": "0.1.0", "entry_point": "named.wasm",
        "block_types": {"note": {"id": "00000000-0000-0000-0000-000000000007",
            "display_name": "Note", "icon": "\ue0cc", "color": [0, 0, 0],
            "module": "note_types.wasm"}}}"#,
)];

/// Makes a block of `NAMED_TYPES` named `name` in `parent`, from another device than the stack's.
async fn make_named(
    peer: &be_block_client::Peer<be_block_store::MemoryStore>,
    parent: be_block_graph::BlockParent,
    name: &str,
) -> Uuid {
    let named = be_block_content::BlockMetadata::named(name);
    peer.create_block(Uuid::now_v7(), Uuid::from_u128(7), parent, &named, false)
        .await
        .expect("the server takes the block")
        .id
}

/// Waits until this device listed the whole tree of `entry`.
fn is_listed(entry: Uuid) {
    wait_until("listed the whole tree", |shared| {
        let peer = shared.peer.as_ref();
        peer.is_some_and(|peer| peer.listed_through(entry).is_some())
    });
}

/// Waits until the table of names finds these for `text`, each block's name after those of its
/// folders.
fn finds(text: &str, paths: &[&str]) {
    let ask = Search {
        text: text.to_owned(),
        most: 50,
        ..Search::default()
    };
    crate::wait_until(&format!("found {paths:?} for {text}"), |shared| {
        let mut found: Vec<String> = crate::names::found(shared, &ask)
            .blocks
            .into_iter()
            .map(|block| [block.folders, vec![block.name]].concat().join("/"))
            .collect();
        found.sort();
        (found == paths).then_some(())
    });
}

/// Waits until a search for `text` answers exactly `blocks`, every queued edit indexed.
fn finds_text(text: &str, blocks: &[Uuid]) {
    let ask = Search {
        text: text.to_owned(),
        most: 50,
        ..Search::default()
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    let mut expected = blocks.to_vec();
    expected.sort();
    crate::wait_until(&format!("found {text:?} in what it should"), |shared| {
        let answer = shared.search.answer(&ask)?;
        let mut found: Vec<Uuid> = answer.hits.iter().map(|hit| hit.block_id).collect();
        found.sort();
        (answer.complete && found == expected).then_some(())
    });
}

/// The commits of `block` set aside among the unsent edits.
fn aside(shared: &Shared, block: Uuid) -> usize {
    shared
        .unsent
        .iter()
        .filter(|unsent| unsent.block == block)
        .map(|unsent| unsent.commits.len())
        .sum()
}

/// The commits of a block this device sends, how often it sends one, and the joins of its session, from when
/// it was made.
struct Sends {
    /// A seal whose objects the server lacks is published twice, so they are told by their
    /// commits.
    sealed: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<be_block_commit::CommitId>>>,
    writes: tokio::sync::watch::Receiver<u64>,
    joins: tokio::sync::watch::Receiver<u64>,
    /// How many commits were sent when it last stood (`Sends::stand`).
    stood: usize,
}

/// What copying `block` under `parent` came to.
fn copied(block: Uuid, parent: be_block_graph::BlockParent) -> Result<(Uuid, Uuid), String> {
    runtime().block_on(files::import_copy(block, parent, None, || true))
}

/// What the notices shown to the person say of what they did, `about` in it.
fn notices_about(about: &str) -> Vec<String> {
    let shown = be_host_base::notices::shown().into_iter();
    shown
        .filter(|notice| notice.refusal && notice.message.contains(about))
        .map(|notice| notice.message)
        .collect()
}

/// Waits until a notice says something `about` something, and answers what it says.
fn noticed(about: &str) -> String {
    crate::wait_until("told the person", |_| notices_about(about).pop())
}

impl Sends {
    fn of(harness: &Harness, block: Uuid) -> Self {
        let sealed = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashSet::new()));
        let writes = harness.relay().count({
            let sealed = sealed.clone();
            move |method, args| {
                if method != be_block_protocol::server::__args::SERVER_WRITE {
                    return false;
                }
                let written =
                    be_wasm_ops::decode::<be_block_protocol::server::__args::ServerWriteArgs>(args);
                let published: Vec<_> = written
                    .into_iter()
                    .flat_map(|written| written.ops)
                    .filter_map(|op| match op {
                        be_block_protocol::Op::Publish {
                            block: of,
                            commit: Some(commit),
                            ..
                        } if of == block => Some(commit.id),
                        _ => None,
                    })
                    .collect();
                sealed.lock().unwrap().extend(published.iter().copied());
                !published.is_empty()
            }
        });
        Self {
            sealed,
            writes,
            joins: harness.joins(block),
            stood: 0,
        }
    }

    /// Whether the stack owes a seal of `block`, its only one, or sent one since it last stood.
    fn due(&self, shared: &Shared) -> bool {
        shared.owing > 0 || self.sealed.lock().unwrap().len() > self.stood
    }

    /// Moves the stack's manual clock on until the server was sent something of `block` since the
    /// last time and the person is told it does not take it, and checks that nothing of it is
    /// sealed, sent, joined or set aside any more, whatever flushes.
    fn stand(&mut self, block: Uuid, what: &str) {
        let refused = |shared: &Shared| {
            self.sealed.lock().unwrap().len() > self.stood
                && (shared
                    .kept_back
                    .get(&(block, crate::worker::Kept::NotTaken)))
                .is_some_and(|kept| kept.told.contains("does not take"))
                && shared.owing == 0
                && shared.waiting == 0
                && !shared.draining
        };
        while crate::wait_until(what, |shared| match refused(shared) {
            true => Some(false),
            false => (shared.owing > 0).then_some(true),
        }) {
            let progressed = with_shared(|shared| shared.progressed).expect("the stack is running");
            pass_a_quiet_interval();
            wait_until(what, |shared| {
                refused(shared) || shared.progressed != progressed
            });
        }
        self.stood = self.sealed.lock().unwrap().len();
        let (writes, joined) = (*self.writes.borrow(), *self.joins.borrow());
        flush();
        flush();
        assert_eq!(unsent_commits(block), 0, "a copy was set aside");
        assert_eq!(
            self.sealed.lock().unwrap().len(),
            self.stood,
            "sealed again"
        );
        assert_eq!(*self.writes.borrow(), writes, "sent again");
        assert_eq!(*self.joins.borrow(), joined, "the replica joined again");
    }
}

/// Has another device give `block` a name that leaves its metadata room for a few letters, not
/// for a prefix of `MAX_NAME_BYTES`: content the server takes or not by its prefix's length.
fn name_with_little_room(harness: &Harness, block: Uuid) -> String {
    use be_block_content::NAME;
    runtime().block_on(async {
        let another = harness.outside_peer().await;
        let named = async |name: &String| {
            another
                .define(block, |metadata| metadata.insert(&NAME, name))
                .await
                .expect("the server takes the name")
        };
        let short = named(&"n".to_owned()).await.metadata.len();
        let name = "n".repeat(be_server::limits::MAX_METADATA_BYTES - short - 110);
        named(&name).await;
        name
    })
}

/// `name_with_little_room`, once this device's own replica of `block` holds the name.
fn named_with_little_room(harness: &Harness, block: Uuid) {
    let name = name_with_little_room(harness, block);
    wait_until("heard the name", |shared| {
        // The listing has the name before the replica is on the head that gives it.
        let served = shared
            .peer
            .as_ref()
            .and_then(|peer| peer.known_remote_head(block));
        shared.owing == 0
            && shared.graph.get(block).is_some_and(|node| {
                node.metadata.name().as_ref() == Some(&name) && node.head == served
            })
    });
}

/// The name and the prefix of rows the server has of the database `block`.
fn named_and_prefixed(harness: &Harness, block: Uuid) -> (Option<String>, Option<String>) {
    runtime().block_on(async {
        let another = harness.outside_peer().await;
        let summary = another.summary(block).await.expect("the database is read");
        let metadata = another.metadata(&summary).expect("its metadata opens");
        (
            metadata.get(&be_block_content::NAME),
            metadata.get(&be_block_content::ROW_PREFIX),
        )
    })
}

fn unsent_commits(block: Uuid) -> usize {
    crate::wait_until("read the unsent edits", |shared| Some(aside(shared, block)))
}

/// A counter of this device's holding 1 sealed online, 2 the server ordered and this device
/// sealed only once the connection was gone, and 4 made and sealed offline above it: both seals
/// wait in the outbox, and the server's journal is still on the commit under them.
fn counter_with_two_seals_waiting(harness: &Harness) -> Uuid {
    let block = counter_with_an_edit_ordered_past_its_seal();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    flush();
    wait_until("sealed the ordered edit on the device", |shared| {
        shared.waiting > 0
    });
    add(block, 4);
    wait_for_count(block, 7);
    flush();
    wait_until("sealed the offline edit above it", |shared| {
        shared.waiting > 1
    });
    block
}

/// A counter of this device's holding 1 sealed online, and 2 the server ordered and no seal
/// holds.
fn counter_with_an_edit_ordered_past_its_seal() -> Uuid {
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    add(block, 2);
    wait_for_count(block, 3);
    wait_until("owes a seal for the edit", |shared| shared.owing > 0);
    block
}

/// Waits until `block`'s replica rejoined and the outbox drained, and checks that it, the
/// server's head and the counter opened again each count `expected`.
fn settles_at(harness: &Harness, block: Uuid, expected: i64) {
    let live = |shared: &Shared| {
        shared.connected
            && !shared.arriving
            && shared.blocks.contains_key(&block)
            && !shared.previewed.contains(&block)
    };
    wait_until("rejoined and drained the outbox", |shared| {
        live(shared) && shared.waiting == 0 && !shared.draining
    });
    flush_and_send();
    assert_eq!(count_of(block), Some(expected), "the replica that rejoined");
    let saved = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .open::<CounterContent>(block)
            .await
            .expect("the counter opens from the server")
            .map(|counter| counter.root().value())
    });
    assert_eq!(saved, Some(expected), "the server's head");
    close(block);
    wait_until("closed the counter", |shared| {
        !shared.blocks.contains_key(&block)
    });
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("opened the counter again", live);
    flush_and_send();
    assert_eq!(count_of(block), Some(expected), "opened again");
}

/// A player let in to Join a block this device hosts, admitted on its host channel, on which it
/// said "move north".
struct HostedPlayer {
    player: Member,
    block: Uuid,
    member: be_block_protocol::ClientId,
    channel: be_block_keys::noise::Channel,
    events: tokio::sync::broadcast::Receiver<be_block_client::Event>,
}

impl HostedPlayer {
    fn admit(harness: &Harness, personal: Uuid) -> Self {
        let player = Member::join(harness, personal, "player@example.com", "Player");
        let block = Uuid::new_v4();
        create(
            block,
            CounterContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named("World"),
            None,
            false,
        );
        flush_and_send();
        open(block, CounterContent::CONTENT_TYPE);
        drop(set_access(
            block,
            player.account(),
            be_block_graph::Access::Join,
        ));
        flush_and_send();
        assert_eq!(status().error, None);
        // Its host component starts once the replica is in the session, and claims the lease.
        wait_until("joined the world's session", |shared| {
            shared.session_hosts.contains_key(&block)
        });
        restart_host(block);
        wait_until("hosts the world", |shared| shared.hosted.contains(&block));

        let peer = &player.peer;
        let mut events = peer.connection().subscribe();
        let organization = peer.organization();
        let (channel, member) = player.runtime.block_on(async {
            peer.refresh_contacts().await.expect("the contacts read");
            let joined = peer
                .connection()
                .join(organization, block, be_lib_parts::Hash::from_bytes([3; 32]))
                .await
                .expect("the player joins");
            let host = joined.host.expect("this device hosts");
            let (joining, first) = peer
                .join_host(block, host.account)
                .await
                .expect("the player checks the host");
            peer.connection()
                .send_host(block, None, first)
                .await
                .expect("the first message goes");
            let answer = loop {
                if let be_block_client::Event::Hosted {
                    block: of, payload, ..
                } = events.recv().await.expect("the events go on")
                    && of == block
                {
                    break payload;
                }
            };
            let mut channel = joining.finish(&answer).expect("the host answers");
            peer.connection()
                .send_host(block, None, channel.seal(b"move north"))
                .await
                .expect("the first channel message goes");
            (channel, joined.client)
        });
        Self {
            player,
            block,
            member,
            channel,
            events,
        }
    }
}

/// A chat shared with this device's account, open in an editor, and a message written in it
/// offline, which the server will refuse: the sharer made the account a viewer meanwhile. The
/// device is still offline.
fn said_as_made_a_viewer(
    harness: &Harness,
) -> (
    Uuid,
    Editor<be_type_chat::ChatContent>,
    be_type_chat::ChatEntry,
) {
    let sharer = Someone::register(
        harness.server.directory(),
        &harness.url,
        "sharer@example.com",
        "Sharer",
    );
    let personal = harness.connect_personal();
    let code = made_link(None);
    let runtime = runtime();
    let peer = runtime.block_on(sharer.peer(&harness.url, personal));
    runtime
        .block_on(be_block_client::contacts::accept_link(
            &peer.connection(),
            &sharer.phrase.secret(),
            &sharer.me().card(),
            &code,
            be_block_client::contacts::Expected::Contact,
            &Default::default(),
        ))
        .expect("the sharer accepts the link");
    runtime
        .block_on(peer.refresh_contacts())
        .expect("the sharer lists its contacts");
    let public = peer
        .verified_identity(harness.account)
        .expect("the sharer verified this account through the link");
    let chat = runtime.block_on(async {
        let chat = peer
            .create::<be_type_chat::ChatContent>(be_block_graph::BlockParent::Root)
            .await
            .unwrap();
        peer.share(chat, harness.account, be_block_graph::Access::Edit, &public)
            .await
            .unwrap();
        chat
    });

    ask_for(vec![Query::Shared]);
    wait_until("listed the shared chat", |held| {
        held.graph
            .get(chat)
            .is_some_and(|node| node.access.can_edit())
    });
    let mut editor = Editor::<be_type_chat::ChatContent>::attach_as(chat, "be3.chat");
    // Joined before the connection goes, so the refusal is the server's, not a key this device
    // never got (`a_message_written_after_a_late_join_is_cut_off_shows_as_sending`).
    wait_until("joined the chat's session", |held| {
        held.joined.contains(&chat)
    });
    editor.wait("was sent the chat", |_| true);
    let (_, read) = editor.mirror.read_log(Some(0), 100);
    editor.send(read);

    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let message = be_type_chat::ChatEntry::Message {
        time: 0,
        body: "Can I still write here?".to_owned(),
        reply_to: None,
        attachments: Vec::new(),
    };
    let (_, append) = editor.mirror.append(message.encode(), Default::default());
    editor.send(append);
    editor.until("shows the message as sending", |editor| {
        !editor.kept().is_empty()
    });
    runtime
        .block_on(peer.grant(chat, harness.account, be_block_graph::Access::View))
        .expect("the sharer makes this account a viewer");
    (chat, editor, message)
}

/// Gives the organization a policies block with `policy` alone, answering it with the peer that
/// made it.
async fn with_policy(
    harness: &Harness,
    policy: &be_block_content::Edit,
) -> (
    std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>>,
    Uuid,
) {
    use be_block::{OrganizationPolicies, OrganizationPoliciesContent, Settings, SettingsContent};
    use be_block_content::Root;

    let peer = harness.outside_peer().await;
    let settings = peer.organization_settings();
    let policies = peer
        .create_with_id::<OrganizationPoliciesContent>(
            Uuid::now_v7(),
            be_block_graph::BlockParent::Block(settings),
        )
        .await
        .expect("the policies are made");
    let mut content = OrganizationPoliciesContent::default();
    content.apply(policy);
    peer.save(policies, &content, None)
        .await
        .expect("the policies are saved");
    let head = peer
        .summary(settings)
        .await
        .expect("the settings are read")
        .head;
    let mut held = peer
        .open::<SettingsContent>(settings)
        .await
        .expect("the settings open")
        .unwrap_or_default();
    held.apply(&Settings::set_policy(
        OrganizationPolicies::CONTENT_TYPE,
        policies,
    ));
    peer.save(settings, &held, head)
        .await
        .expect("the settings are saved")
        .published()
        .expect("the settings are published");
    (peer, policies)
}

/// What folders should hold, checked on this device while it is offline and across its
/// restarts, then on the server and on another device.
struct OfflineTree {
    harness: Harness,
    folders: Vec<(Uuid, Vec<Uuid>)>,
    notes: Vec<(Uuid, String, String)>,
}

impl OfflineTree {
    /// A device online, whose blocks made until `leave` the server has.
    fn start() -> Self {
        let tree = Self {
            harness: Harness::start(),
            folders: Vec::new(),
            notes: Vec::new(),
        };
        tree.connect();
        tree
    }

    fn connect(&self) {
        self.harness.connect();
        wait_until("knew the folder's type", |_| {
            is_known(be_type_workspace::FolderContent::CONTENT_TYPE)
        });
        self.ask();
    }

    /// Lists every folder and block of the tree, as the files do.
    fn ask(&self) {
        let folders = self.folders.iter();
        let lists = folders.map(|(folder, _)| Query::References(*folder));
        let blocks = self.notes.iter().map(|(note, ..)| Query::Block(*note));
        ask_for(lists.chain(blocks).collect());
    }

    fn folder(&mut self, parent: be_block_graph::BlockParent, name: &str) -> Uuid {
        let folder = Uuid::new_v4();
        create(
            folder,
            be_type_workspace::FolderContent::CONTENT_TYPE,
            parent,
            be_block_content::BlockMetadata::named(name),
            None,
            false,
        );
        self.folders.push((folder, Vec::new()));
        if let be_block_graph::BlockParent::Block(parent) = parent {
            self.place(parent, folder);
        }
        self.ask();
        folder
    }

    /// Makes a note in `folder` as the files do, then types into it.
    fn note(&mut self, folder: Uuid, name: &str) -> Uuid {
        let note = Uuid::new_v4();
        create(
            note,
            be_type_text::TextContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Block(folder),
            be_block_content::BlockMetadata::named(name),
            Some(be_type_text::TextBlock::of("one\n").written()),
            false,
        );
        self.notes
            .push((note, name.to_owned(), "typed one\n".to_owned()));
        self.place(folder, note);
        self.ask();
        open(note, be_type_text::TextContent::CONTENT_TYPE);
        type_text(note, 0, "typed ");
        wait_until("typed into the note", |shared| {
            text_of(shared, note).as_deref() == Some("typed one\n")
        });
        note
    }

    fn holds(&mut self, folder: Uuid) -> &mut Vec<Uuid> {
        let (_, holds) = self
            .folders
            .iter_mut()
            .find(|(known, _)| *known == folder)
            .expect("the folder is the tree's");
        holds
    }

    fn place(&mut self, folder: Uuid, block: Uuid) {
        assert!(made(change_child(
            folder,
            be_type_workspace::FolderContent::CONTENT_TYPE,
            be_block_content::ChildChange::Add(block)
        )));
        self.holds(folder).push(block);
    }

    fn take_out(&mut self, folder: Uuid, block: Uuid) {
        assert!(made(change_child(
            folder,
            be_type_workspace::FolderContent::CONTENT_TYPE,
            be_block_content::ChildChange::Delete(block)
        )));
        self.holds(folder).retain(|held| *held != block);
    }

    /// Moves `block` as the files do.
    fn move_block(&mut self, block: Uuid, from: Uuid, to: Uuid) {
        self.take_out(from, block);
        self.place(to, block);
        set_parent(block, be_block_graph::BlockParent::Block(to));
    }

    fn rename(&mut self, block: Uuid, name: &str) {
        set_name(block, Some(name.to_owned()));
        for (note, named, _) in &mut self.notes {
            if *note == block {
                name.clone_into(named);
            }
        }
    }

    /// Takes the server away once it has everything.
    fn leave(&mut self) {
        flush_and_send();
        self.check("online");
        self.harness.stop_server();
        wait_until("noticed the server was gone", |shared| !shared.connected);
    }

    /// Everything is where it was left, across two restarts offline and once online again,
    /// where the server and another device have it too.
    fn stays(mut self, end: fn()) {
        for when in ["after a restart offline", "after another"] {
            end();
            self.connect();
            self.check(when);
        }
        self.harness.start_server();
        retry_now();
        wait_until("reconnected and sent what waited", |shared| {
            shared.connected && shared.waiting == 0 && !shared.draining
        });
        flush_and_send();
        self.check("online again");
        stop();
        self.check_elsewhere();
    }

    /// Waits until every folder lists what it should, during which nothing in one reads as
    /// deleted.
    fn check(&self, when: &str) {
        crate::wait_until(&format!("listed the folders {when}"), |shared| {
            let mut deletions = shared.graph.deletions();
            let mut listed = true;
            for (folder, holds) in &self.folders {
                for block in holds {
                    assert_eq!(deletions.root(*block), None, "{block} is deleted {when}");
                }
                let query = Query::References(*folder);
                let found = shared.graph.query(query);
                listed &=
                    shared.graph.ready(query) && found.iter().map(|node| &node.id).eq(holds.iter());
            }
            listed.then_some(())
        });
        with_shared(|shared| {
            let mut deletions = shared.graph.deletions();
            for (note, name, _) in &self.notes {
                let node = shared.graph.get(*note).expect("the note is known");
                assert_eq!(node.metadata.name().as_ref(), Some(name), "{when}");
                let held = self.folders.iter().any(|(_, holds)| holds.contains(note));
                assert_eq!(deletions.root(*note).is_none(), held, "{name} {when}");
            }
        })
        .expect("the stack runs");
    }

    fn check_elsewhere(&self) {
        let other = Device::online(&self.harness);
        let peer = std::sync::Arc::clone(&other.peer.borrow());
        for (folder, holds) in &self.folders {
            let listed = other.runtime.block_on(async {
                let folder = peer.open::<be_type_workspace::FolderContent>(*folder).await;
                let folder = folder.expect("the folder opens on another device");
                folder.map(|folder| folder.references())
            });
            assert_eq!(&listed.unwrap_or_default(), holds, "on another device");
        }
        for (note, name, _) in &self.notes {
            let summary = other.runtime.block_on(peer.summary(*note));
            let summary = summary.expect("the server has the note");
            let named = peer.metadata(&summary).expect("its name opens").name();
            assert_eq!(named.as_ref(), Some(name));
            let held = self.folders.iter().any(|(_, holds)| holds.contains(note));
            assert_eq!(summary.held, held, "{name} is held by its folder there");
        }
        for (note, name, text) in &self.notes {
            assert_eq!(&other.read(*note), text, "{name} on another device");
        }
    }
}

fn quit() {
    flush();
    stop();
}

/// Ends as a kill does, once what was typed and made is written down but nothing waits for a
/// seal.
fn kill() {
    wait_until("wrote down every edit", |shared| shared.undurable == 0);
    crash();
    platform::wait_for_stopped();
}

/// Waits until what a killed run left unsealed is sealed and sent.
fn sent_what_was_left() {
    wait_until("sealed what was left and sent it", |shared| {
        shared.connected
            && shared.left_by_earlier_run == (0, 0)
            && shared.waiting == 0
            && !shared.draining
    });
}

/// A count of which the end is gone: damaged as a whole, so it doesn't open.
struct Damaged;

impl BlockContent for Damaged {
    const CONTENT_TYPE: Uuid = CounterContent::CONTENT_TYPE;

    fn encode(&self) -> Vec<u8> {
        let mut bytes = CounterContent::default().encode();
        bytes.pop();
        bytes
    }

    fn decode(_: &[u8]) -> Result<Self, be_block_content::ContentError> {
        Ok(Self)
    }
}

/// Folders in a workspace: an attic with an orchard in it, a cellar and a loft, sent and asked for.
/// Answers the attic, the cellar, the loft and the orchard.
fn four_folders() -> [Uuid; 4] {
    use be_block_graph::BlockParent;
    use be_type_workspace::{FolderContent, WorkspaceContent};
    let made_in = |content_type, parent, name| {
        let block = Uuid::new_v4();
        let metadata = be_block_content::BlockMetadata::named(name);
        create(block, content_type, parent, metadata, None, false);
        block
    };
    let folder = FolderContent::CONTENT_TYPE;
    let team = made_in(WorkspaceContent::CONTENT_TYPE, BlockParent::Root, "Team");
    let within = |parent, name| made_in(folder, BlockParent::Block(parent), name);
    let (attic, cellar) = (within(team, "Attic"), within(team, "Cellar"));
    let (loft, orchard) = (within(team, "Loft"), within(attic, "Orchard"));
    wait_until("knew folders", |_| is_known(folder));
    let listed = be_block_content::ChildChange::Add(orchard);
    assert!(made(change_child(attic, folder, listed)));
    let folders = [attic, cellar, loft, orchard];
    ask_for(folders.map(Query::Block).to_vec());
    flush_and_send();
    folders
}

/// Moves `block` from one folder to another, as an app does: each folder's list, and its place.
fn move_between(block: Uuid, from: Uuid, to: Uuid) {
    use be_block_content::ChildChange;
    let folder = be_type_workspace::FolderContent::CONTENT_TYPE;
    assert!(made(change_child(to, folder, ChildChange::Add(block))));
    set_parent(block, be_block_graph::BlockParent::Block(to));
    let gone = ChildChange::Delete(block);
    assert!(made(change_child(from, folder, gone)));
    wait_until("moved it here", |shared| {
        let lists = |folder| shared.graph.get(folder)?.refers_to(block);
        lists(from) == Some(false) && lists(to) == Some(true)
    });
}
