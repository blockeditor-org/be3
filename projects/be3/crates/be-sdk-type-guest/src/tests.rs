use std::collections::{BTreeMap, BTreeSet, VecDeque};

use be_block_commit::{CommitId, Run};
use be_block_content::blob::{Blob, BlobKind};
use be_block_content::{BlockContent, ChildChange, Landed, LiveEdit, Root};
use be_block_model::{
    Anchor, BlockRef, Change as ModelChange, Count, Document, Edit, List, Model, ObjectId, Text,
};
use be_block_protocol::ClientId;
use be_block_protocol::{JoinedParticipant, Journal, JournalBase, MembershipChange, SessionState};
use be_block_session::{Membership, Resume, Sequencer};
use be_lib_parts::Hash;
use be_sdk_type_api::Change;
use be_sdk_type_api::Changed;
use be_sdk_type_api::Description;
use be_sdk_type_api::EditorId;
use be_sdk_type_api::Endpoint;
use be_sdk_type_api::Opening;
use be_sdk_type_api::Publication;
use be_sdk_type_api::PublishOutcome;
use be_sdk_type_api::Recipients;
use be_sdk_type_api::Reply;
use be_sdk_type_api::SessionTag;
use be_sdk_type_api::Status;
use be_sdk_type_api::UndoState;
use be_sdk_type_api::host::embed::Call;
use be_sdk_type_api::ops::Connection;
use be_sdk_type_api::ops::Incoming;
use be_sdk_type_api::ops::OpId;
use be_sdk_type_api::ops::Outcome;
use be_sdk_type_api::ops::Side;
use be_sdk_type_api::ops::guest::Executor;
use be_sdk_type_api::ops::watch::Watch;
use be_sdk_type_api::replicas::embed::Replica;
use uuid::Uuid;

use crate::{
    Module, Registration,
    editor::{EditorMirror, FromEditor, Gesture, ToEditor},
    wire::{Entry, Submitted},
};
use be_block_content::{Merge, PartReader};
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

mod a_block_that_what_is_locked_does_not_name_leaves_it;
mod a_break_ends_a_burst_but_not_an_open_gesture;
mod a_burst_of_view_state_writes_is_journaled_as_one_put_each;
mod a_cancelled_drag_tells_peers_to_drop_it;
mod a_child_change_some_of_which_is_locked_is_refused_whole;
mod a_child_change_to_a_folder_this_build_cannot_read_is_answered_as_locked;
mod a_child_only_something_damaged_names_leaves_and_takes_that_with_it;
mod a_commit_refused_as_the_outbox_drains_fails_its_edit_instead_of_settling_it;
mod a_conflicting_merge_keeps_the_unsealed_side_as_a_commit;
mod a_document_hands_back_what_its_save_wrote;
mod a_documents_parts_cross_the_type_protocol_in_their_shape;
mod a_drag_begun_before_the_last_ones_commit_lands_leaves_that_commit_showing;
mod a_drag_given_again_to_a_replica_opened_again_is_one_undo_step;
mod a_drag_that_commits_is_described_with_it;
mod a_drain_of_an_earlier_seal_leaves_an_edit_kept_after_it_sending;
mod a_failed_merge_whose_next_try_cannot_start_is_tried_again;
mod a_file_maps_to_a_block_and_back;
mod a_gesture_is_one_undo_step_and_quick_edits_absorb;
mod a_head_written_offline_merges_once_its_replica_opens;
mod a_held_drag_tells_peers_each_edit_and_the_edit_it_commits_through;
mod a_held_layer_the_order_already_holds_is_not_shown;
mod a_holder_demoted_while_its_put_is_pending_sends_the_edit_to_the_new_holder;
mod a_holder_follows_whoever_claims_the_lease;
mod a_holder_streaming_faster_than_a_seal_restarts_and_loses_nothing;
mod a_holder_that_crashes_mid_drag_leaves_no_layer_on_its_peer;
mod a_holder_whose_merge_cannot_read_its_parts_makes_no_due_seal_that_would_be_rejected;
mod a_holder_whose_merge_cannot_read_its_parts_owes_no_seal_until_it_can;
mod a_holder_whose_own_edits_two_replacements_dropped_seals_a_full_journal;
mod a_holder_whose_seal_a_peer_outpaces_restarts_and_loses_nothing;
mod a_holder_whose_start_over_was_refused_follows_the_next_holder;
mod a_holder_with_nothing_to_do_sets_no_timer;
mod a_holders_edit_too_large_to_relay_goes_by_its_part_and_is_committed_at_once;
mod a_holders_edit_too_large_to_relay_is_lacking_until_its_part_is_put_and_appended;
mod a_journal_another_build_wrote_is_dropped_and_the_block_marked;
mod a_late_joiner_places_an_insert_after_an_item_removed_before_it_joined;
mod a_late_joiner_types_where_it_sees_the_caret;
mod a_layer_too_large_for_a_peer_to_show_is_told_no_more;
mod a_log_longer_than_a_page_is_folded_whole;
mod a_long_drag_is_told_whole_every_few_frames;
mod a_merge_a_replica_is_reloaded_from_counts_as_holding_its_edits;
mod a_merge_by_parts_waits_for_the_parts_it_reads_and_never_resolves_without_them;
mod a_merge_lost_with_its_connection_is_made_again_at_once_in_the_devices_own_session;
mod a_merge_that_cannot_be_combined_waits_for_the_next_edit;
mod a_merge_that_cannot_read_its_parts_is_reported_once_and_tried_again_on_a_timer;
mod a_merge_that_could_not_be_sent_is_tried_again_on_a_timer;
mod a_merge_that_failed_is_not_retried_by_a_replica_that_stopped_owning_the_session;
mod a_merge_that_waits_for_something_other_than_a_part_is_reported_not_waited_for;
mod a_merge_the_server_cannot_take_is_made_again_on_its_newest_head;
mod a_merge_the_server_refuses_for_good_waits_for_the_next_edit;
mod a_merge_whose_head_moved_as_it_was_asked_for_is_made_again_and_told_to_no_one;
mod a_merge_whose_state_is_too_large_to_go_inline_goes_by_a_part;
mod a_merge_whose_state_part_was_not_put_before_a_rejoin_counts_each_edit_once;
mod a_merge_with_nothing_unsealed_is_not_taken_for_a_seal_of_the_head_it_goes_over;
mod a_missed_frame_of_a_second_drag_keeps_the_first_committing_beneath_it;
mod a_module_answers_stateless_requests;
mod a_new_holder_recovers_edits_from_the_journal_of_one_that_crashed;
mod a_new_holder_replays_a_journaled_edit_by_its_part;
mod a_part_longer_than_any_edit_is_not_read;
mod a_peer_edit_numbered_first_goes_beneath_an_unconfirmed_edit;
mod a_peer_joining_mid_drag_is_told_the_layer_as_it_joins;
mod a_peer_keeps_its_unconfirmed_edit_through_a_reload;
mod a_peer_layer_committing_as_an_entry_no_replica_reads_leaves_with_it;
mod a_peer_layer_committing_with_a_kept_stash_leaves_with_it;
mod a_peer_layer_told_it_commits_after_the_order_passed_its_entry_is_not_shown;
mod a_peer_layer_too_large_to_show_is_not_previewed_until_its_next;
mod a_peer_layer_too_many_bytes_to_show_is_not_previewed_until_its_next;
mod a_peer_layer_whose_commit_the_order_passes_over_leaves;
mod a_peer_reads_a_part_again_when_a_read_fails;
mod a_peer_replaces_the_content_and_the_holder_takes_it;
mod a_peer_running_another_build_is_refused;
mod a_peer_still_loading_as_it_joins_mid_drag_previews_it_once_loaded;
mod a_peer_takes_the_lease_with_what_the_holder_had_not_sealed;
mod a_peer_that_joins_mid_drag_previews_it;
mod a_peer_that_missed_a_frame_asks_for_the_layer_whole;
mod a_peer_that_missed_frames_asks_for_the_layer_once;
mod a_peer_that_takes_the_lease_after_a_seal_publishes_on_top_of_it;
mod a_peer_that_takes_the_lease_saves_its_edit_too_large_to_relay;
mod a_peer_typing_while_the_holder_types_keeps_both_runs_whole;
mod a_peers_cancelled_drag_leaves_its_mirror_in_one_landing;
mod a_peers_edit_after_it_reopens_on_the_same_connection_lands;
mod a_peers_edit_too_large_to_relay_is_lacking_until_the_holder_accepts_it;
mod a_peers_edit_too_large_to_relay_lands_once;
mod a_peers_edit_too_large_to_relay_lands_once_when_the_holder_leaves;
mod a_peers_held_drag_is_never_sealed_or_undone_by_the_peer;
mod a_peers_held_drag_shows_on_each_frame_and_leaves_at_its_commit;
mod a_peers_move_of_an_item_held_mid_drag_shows_beneath_the_held_move;
mod a_peers_paste_too_large_to_relay_lands_once_over_the_holders_unsealed_edits_and_undoes_alone;
mod a_peers_put_that_failed_is_tried_again;
mod a_peers_undo_beneath_a_drag_undoes_its_own_edit_alone;
mod a_range_read_under_a_replica_opened_after_a_release_is_answered_once_and_the_released_ones_to_no_one;
mod a_reader_outside_the_session_passes_over_a_copy_of_an_edit_the_order_holds;
mod a_reader_outside_the_session_replays_a_journal_whose_base_and_edit_go_by_parts;
mod a_readers_held_layer_is_dropped_by_its_peers;
mod a_refused_stash_sent_again_offline_counts_once;
mod a_rejected_seal_merges_the_newer_head_and_publishes_again;
mod a_replaced_file_takes_none_of_the_old_files_header;
mod a_replacement_after_a_merge_wins_outright_and_one_before_it_is_merged;
mod a_replacement_heard_before_the_merge_it_was_numbered_after_stands;
mod a_replacement_in_the_journal_replaces_what_a_replica_opens_on;
mod a_replacement_keeps_a_peers_unconfirmed_edits_in_history;
mod a_replacement_made_while_the_holder_is_gone_reaches_every_peer;
mod a_replacement_made_while_the_holder_is_gone_reaches_the_holder_that_takes_the_lease;
mod a_replacement_mid_drag_ends_it;
mod a_replacement_on_its_way_is_not_counted_as_held_by_the_head;
mod a_replacement_on_the_peer_drops_the_layer_it_previews;
mod a_replacement_refused_while_dropped_edits_wait_leaves_undo_alone;
mod a_replica_opened_again_as_it_joins_keeps_its_undo_steps;
mod a_replica_opened_beside_another_and_that_one_each_hear_the_other;
mod a_replica_opening_on_a_base_whose_state_part_will_not_read_opens_with_edits_lost;
mod a_replica_released_before_its_edit_is_numbered_says_the_order_lacks_it;
mod a_replica_that_gains_the_lease_takes_a_head_it_heard_of_before;
mod a_replica_that_gave_up_on_the_journal_opens_again_once_the_holder_seals;
mod a_replica_that_loads_only_the_header_reads_the_payload_on_demand;
mod a_replica_that_waits_for_a_seal_it_cannot_read_closes;
mod a_replica_whose_content_does_not_decode_tells_its_editors_it_failed;
mod a_replica_whose_journal_is_not_yet_to_be_had_tells_its_editors_nothing;
mod a_replica_whose_opening_is_not_yet_to_be_had_runs_nothing_on_default_content;
mod a_replica_whose_opening_is_not_yet_to_be_had_says_the_order_lacks_its_edits;
mod a_restart_in_flight_as_a_head_moves_leaves_every_replica_in_the_same_run;
mod a_restart_keeps_a_peers_pending_edit_and_the_peers_cursors;
mod a_restart_on_a_seal_the_order_moved_past_keeps_what_came_after;
mod a_restart_replayed_on_a_journal_from_an_earlier_seal_carries_alike;
mod a_restart_that_removes_the_dragged_item_ends_it;
mod a_restart_waits_for_the_holder_to_be_alone_below_the_ceiling;
mod a_seal_answered_as_the_session_ended_takes_none_of_this_devices_edits;
mod a_seal_answered_before_the_host_noted_the_session_ended_takes_none_of_this_devices_edits;
mod a_seal_counted_in_another_run_of_the_order_is_merged_not_taken_as_news;
mod a_seal_mid_drag_leaves_the_drag_out_of_the_commit;
mod a_seal_rejected_after_edits_journaled_during_it_merges_and_publishes_them_once;
mod a_seal_that_failed_is_tried_again_on_a_timer_and_owes_nothing_meanwhile;
mod a_seal_the_server_let_go_of_leaves_its_replica_on_the_next;
mod a_seal_the_server_refuses_for_good_waits_for_the_next_edit;
mod a_seal_waiting_behind_a_refused_merge_is_not_made;
mod a_seal_waiting_on_its_state_part_lets_a_reload_land_first;
mod a_seal_whose_journal_did_not_reach_the_server_opens_as_the_seal;
mod a_second_undo_before_the_drags_editor_hears_undoes_the_step_before;
mod a_session_tag_changes_as_an_operation_gains_a_variant;
mod a_session_tag_is_the_same_in_every_build;
mod a_session_whose_state_outgrows_a_base_still_seals_by_its_part;
mod a_small_edit_after_a_large_one_lands_in_order_when_the_holder_reads_late;
mod a_snapshot_counts_an_editors_refused_operation;
mod a_start_over_the_server_never_took_is_sent_again_with_nothing_else_moving;
mod a_stash_to_keep_nobody_answers_for_goes_again_on_a_timer;
mod a_stash_to_keep_that_was_never_answered_goes_again;
mod a_status_counts_the_local_edits_its_replica_took_since_it_opened;
mod a_status_says_some_is_unread_as_edits_take_it_and_bring_it_back;
mod a_submission_stuck_unnumbered_says_what_its_replica_heard;
mod a_typed_edit_during_a_held_drag_reaches_peers_at_once;
mod an_append_under_a_replica_opened_after_a_release_is_answered_once_and_the_released_ones_to_no_one;
mod an_earlier_layer_told_after_a_newer_one_is_dropped;
mod an_edit_a_full_journal_refused_lands_once_a_merge_trims_it;
mod an_edit_a_full_journal_refused_lands_though_a_stash_was_refused_after_it;
mod an_edit_a_full_journal_refused_lands_though_the_refusal_came_after_the_seal;
mod an_edit_a_peers_replacement_dropped_unsent_stays_dropped_after_a_crash;
mod an_edit_a_replacement_dropped_unsent_outlives_a_crash_though_more_was_typed;
mod an_edit_by_its_part_given_again_lands_once_though_its_first_copy_comes_late;
mod an_edit_carried_over_a_restart_given_again_as_typed_goes_as_it_was_carried;
mod an_edit_carried_over_a_restart_live_sends_its_editor_no_snapshot;
mod an_edit_given_again_lands_once_though_its_first_copy_comes_late;
mod an_edit_held_behind_one_whose_order_came_during_a_seal_goes_once_the_seal_lands;
mod an_edit_is_lacking_until_the_server_holds_it;
mod an_edit_kept_across_a_stop_lands_where_it_was_made_though_its_editor_was_shown_a_reload;
mod an_edit_kept_from_before_a_head_was_taken_lands_where_it_was_made;
mod an_edit_made_after_a_stash_a_full_journal_refused_lands_after_it;
mod an_edit_made_before_a_restart_its_editor_was_not_shown_lands_where_it_was_made;
mod an_edit_numbered_before_a_replacement_lands_is_kept_though_its_author_is_gone;
mod an_edit_numbered_while_its_replica_was_deaf_lands_once_after_another_seals_it;
mod an_edit_numbered_while_its_replica_was_deaf_lands_once_after_it_reopens;
mod an_edit_refused_with_no_seal_to_follow_goes_again_after_a_while;
mod an_edit_still_unsent_when_its_replicas_merge_landed_lands_after_a_crash;
mod an_edit_this_build_does_not_know_locks_the_block_and_stays_in_the_journal;
mod an_edit_to_what_this_build_cannot_read_is_sent_nowhere;
mod an_edit_waits_for_a_start_over_the_server_refused_until_it_lands;
mod an_edit_whose_first_copy_is_passed_over_is_given_again_after_a_crash;
mod an_edit_whose_origin_aged_out_of_the_base_fails_as_possibly_sent;
mod an_editor_after_an_edit_is_not_sent_the_stored_bytes;
mod an_editor_cancels_a_gesture_the_replica_ended_so_its_late_frames_never_count;
mod an_editor_is_not_told_again_a_snapshot_it_holds_when_its_replica_reopens;
mod an_editor_is_shown_the_content_before_the_host_is_told_what_describes_it;
mod an_editor_joins_with_a_snapshot_and_follows_operations;
mod an_editor_keeps_its_landed_edits_through_a_replica_reopened_under_it;
mod an_editor_long_after_the_opening_is_not_sent_the_stored_bytes;
mod an_editor_reads_content_its_replica_could_not_open_as_failed;
mod an_editor_several_reloads_behind_a_reopening_types_where_it_shows;
mod an_editor_that_detaches_mid_group_leaves_its_group_as_a_step_where_it_left;
mod an_editor_types_where_it_shows_though_a_reload_from_before_a_stop_was_given_again;
mod an_editors_calls_are_answered_once_though_its_replica_reopens_before_the_answers;
mod an_editors_edit_made_before_two_restarts_it_was_not_shown_lands;
mod an_editors_range_read_is_answered_once_though_its_replica_reopens_before_its_parts_are_read;
mod an_entry_no_build_can_read_is_passed_over_by_every_replica;
mod an_entry_told_better_replaces_the_one_held_and_unknown_never_does;
mod an_external_publish_merges_into_a_live_replica;
mod an_hour_of_steady_edits_makes_about_twelve_commits;
mod an_operation_adds_a_part_by_its_hash;
mod an_own_edit_numbered_behind_what_the_replica_applied_is_an_error;
mod an_undo_mid_drag_sends_its_editor_one_snapshot_at_most;
mod asking_again_and_again_is_answered_once_per_frame;
mod cancelling_one_of_two_drags_keeps_the_other;
mod child_changes_become_edits_of_the_parent;
mod closing_right_after_a_replacement_describes_it_first;
mod closing_seals_and_releases;
mod concurrent_edits_converge;
mod edits_a_replacement_drops_unsent_stay_with_the_host_until_their_stash_is_in_the_order;
mod edits_after_an_own_entry_the_journal_holds_are_sent_again_though_the_base_names_no_longer_their_origin;
mod edits_are_committed_once_they_rest_for_the_quiet_interval;
mod edits_given_again_before_the_host_hears_of_a_restart_land_where_they_were_made;
mod edits_kept_across_a_stop_land_where_they_were_made_though_the_order_restarted_since;
mod edits_made_before_a_join_land_where_they_were_made;
mod edits_on_their_way_when_another_head_lands_land_on_it;
mod edits_peer_ops_and_a_close_during_a_pending_merge_wait_behind_it_and_land_on_its_result;
mod edits_two_replacements_drop_unsent_are_in_the_order_one_stash_after_another;
mod edits_waiting_behind_a_merge_undo_as_made_not_as_handled;
mod frames_a_drag_sends_after_an_undo_cancelled_it_write_nothing;
mod kept_edits_wait_for_the_commit_they_were_made_on;
mod of_two_edits_one_submission_held_each_lands_once_whenever_it_comes;
mod one_editors_two_drags_end_on_their_own;
mod peer_messages_reach_one_peer_or_all_of_them;
mod peers_keep_what_the_holder_typed_while_its_seal_was_out;
mod presence_reaches_late_joiners_and_leaves_with_its_client;
mod replay_outside_a_session_refuses_a_journal_holding_a_restart;
mod seeded_edits_land_beside_the_text_they_were_made_beside;
mod seeded_stops_and_late_copies_land_each_edit_once;
mod status_cuts_count_a_held_drag_once_it_commits;
mod tentative;
mod the_first_editor_is_sent_the_stored_bytes_and_the_next_what_they_hold;
mod the_host_is_told_once_what_edits_given_again_became;
mod the_hosts_own_edit_given_again_lands_where_it_was_made;
mod the_next_editor_holds_the_lease_once_its_holder_leaves;
mod the_places_missing_between_a_logs_entries_are_told_in_order;
mod three_devices_tell_each_other_apart_alike_and_still_do_as_one_leaves;
mod two_drags_in_one_block_commit_as_one_step_when_the_second_ends;
mod two_editors_of_one_block_on_one_device_each_land_what_they_type_unheard;
mod two_editors_typing_at_once_keep_their_own_undo_steps;
mod two_edits_carried_over_a_restart_each_go_again_as_they_were_carried;
mod two_oversized_edits_in_a_row_land_in_order;
mod two_peers_dragging_at_once_each_see_their_own_drag_on_top;
mod two_replicas_append_to_one_log_and_fold_it_in_one_order;
mod typing_and_a_peers_edit_during_a_held_drag_send_editors_no_snapshot;
mod typing_behind_an_unconfirmed_edit_goes_out_as_one_edit;
mod typing_while_a_seal_waits_for_the_server_shows_at_once;
mod undo_mid_drag_cancels_it;
mod undo_reverts_only_this_devices_edit;
mod undo_steps_from_before_a_join_change_what_they_changed;
mod undo_steps_name_no_text_of_a_replica_opened_without_its_session_state;
mod what_a_replacement_drops_is_kept_once_a_stash_that_failed_goes_through;
mod what_a_replacement_drops_is_kept_though_whoever_asked_for_it_is_gone;
mod what_a_replacement_drops_outlives_a_crash_before_its_stash_is_in_the_order;
mod what_is_typed_right_before_a_replacement_is_kept_once;
mod what_is_typed_while_a_replacement_is_on_its_way_is_kept;
mod what_is_typed_while_a_seal_waits_on_the_server_is_journaled_at_once;
mod what_is_typed_while_a_seal_waits_survives_a_crash_before_the_seal_is_answered;

#[derive(Clone, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
struct Checklist {
    items: List<ChecklistItem>,
}

#[derive(Clone, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
struct ChecklistItem {
    text: String,
    done: bool,
}

/// `ChecklistItem` as a newer build writes it: with something more that must be understood.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PinnedItem {
    text: String,
    #[schema(critical)]
    pinned: bool,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PinnedChecklist {
    items: List<PinnedItem>,
}

fn a_pinned_checklist() -> (ObjectId, Document<PinnedChecklist>) {
    let item = ObjectId::new();
    let kept = PinnedItem {
        text: "kept".to_owned(),
        pinned: true,
    };
    let items = List::with_ids([(item, kept)]);
    (item, Document::new(&PinnedChecklist { items }))
}

impl Checklist {
    fn add(text: &str) -> (ObjectId, Edit) {
        let item = ChecklistItem {
            text: text.to_owned(),
            done: false,
        };
        let (id, change) = Self::ITEMS.insert(ObjectId::ROOT, Anchor::End, &item);
        (id, change.into())
    }

    fn set_text(item: ObjectId, text: &str) -> Edit {
        ChecklistItem::TEXT.set(item, &text.to_owned()).into()
    }

    fn remove(item: ObjectId) -> Edit {
        ModelChange::remove(item).into()
    }
}

impl Root for Checklist {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6368_6563_6b6c_6973_742d_626c_6f63_6b31);
}

type ChecklistContent = Document<Checklist>;

struct Bytes;

impl BlobKind for Bytes {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6279_7465_732d_6669_7874_7572_6500_0001);

    type Header = String;

    fn name(header: &String) -> &str {
        header
    }
}

impl crate::BlobFile for Bytes {
    const ANY_FILE: bool = true;
    const FILE_EXTENSIONS: &'static [&'static str] = &[];
    const MIME_TYPES: &'static [&'static str] = &[];

    fn header(name: &str) -> String {
        name.to_owned()
    }

    fn media_type(_: &String, _: &[u8]) -> String {
        String::new()
    }

    fn claims(_: &str, _: &[u8]) -> bool {
        true
    }
}

type FileContent = Blob<Bytes>;

#[derive(Clone, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
struct Counter {
    count: Count,
}

impl Counter {
    fn add(by: i64) -> Edit {
        Self::COUNT.add(ObjectId::ROOT, by).into()
    }
}

impl Root for Counter {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x636f_756e_7465_722d_626c_6f63_6b2d_0001);
}

type CounterContent = Document<Counter>;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Prose {
    body: Text,
}

impl Root for Prose {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x7072_6f73_652d_6669_7874_7572_6500_0001);
}

type ProseContent = Document<Prose>;

/// What a reader outside the session asks to be replayed: a journal on its base.
fn outside(journal: be_sdk_type_api::Journal) -> crate::replica::Replay {
    crate::replica::Replay {
        held: journal.base.sequence,
        journal,
        commits: Vec::new(),
        organization: uuid::Uuid::nil(),
    }
}

fn prose(content: &ProseContent) -> String {
    content
        .text(ObjectId::ROOT, Prose::BODY)
        .map_or_else(String::new, |body| {
            String::from_utf8_lossy(&body.items()).into_owned()
        })
}

fn prose_of(text: &str) -> ProseContent {
    Document::new(&Prose {
        body: Text::new(text),
    })
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Folder {
    entries: List<FolderEntry>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct FolderEntry {
    block: BlockRef,
}

impl Root for Folder {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x666f_6c64_6572_2d66_6978_7475_7265_0001);

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let held = document.root();
        let listed = |block: Uuid| {
            held.entries
                .iter()
                .filter(move |entry| entry.block.0 == block)
        };
        Some(match change {
            ChildChange::Add(block) if listed(block).next().is_some() => Edit::default(),
            ChildChange::Add(block) => Self::ENTRIES
                .insert(
                    ObjectId::ROOT,
                    Anchor::End,
                    &FolderEntry {
                        block: BlockRef(block),
                    },
                )
                .1
                .into(),
            ChildChange::Delete(block) => listed(block)
                .map(|entry| ModelChange::remove(entry.id))
                .collect(),
            ChildChange::Replace { old, new } => listed(old)
                .map(|entry| FolderEntry::BLOCK.set(entry.id, &BlockRef(new)))
                .collect(),
            ChildChange::Reorder { .. } => return None,
        })
    }
}

type FolderContent = Document<Folder>;

const BLOCK: Uuid = Uuid::from_u128(0xb10c);
const ORGANIZATION: Uuid = Uuid::from_u128(0x0e9);
const TAG: SessionTag = SessionTag([7; 32]);

fn checklist_module() -> Module {
    crate::Module::new(vec![
        Registration::of::<ChecklistContent>().undo::<ChecklistContent>(),
    ])
}

fn counter_module() -> Module {
    Module::new(vec![
        Registration::of::<CounterContent>().undo::<CounterContent>(),
    ])
}

/// A counter with a signed log, whose name is what its log says, in the log's order.
#[derive(Clone, Debug, Default, PartialEq)]
struct Logbook {
    counter: CounterContent,
    said: Vec<String>,
}

impl BlockContent for Logbook {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6c6f_6762_6f6f_6b2d_626c_6f63_6b2d_0001);

    fn encode(&self) -> Vec<u8> {
        self.counter.encode()
    }

    fn decode(bytes: &[u8]) -> Result<Self, be_block_content::ContentError> {
        Ok(Self {
            counter: CounterContent::decode(bytes)?,
            said: Vec::new(),
        })
    }

    fn name(&self) -> Option<String> {
        (!self.said.is_empty()).then(|| self.said.join(" "))
    }
}

impl LiveEdit for Logbook {
    type Op = Edit;

    be_block_content::names_no_positions!();

    fn locked(&self, operation: &Edit) -> be_block_content::Locked {
        LiveEdit::locked(&self.counter, operation)
    }

    fn unread_naming(&self, block: Uuid) -> Option<be_block_content::Misread> {
        LiveEdit::unread_naming(&self.counter, block)
    }

    fn apply(&mut self, operation: &Edit) {
        self.counter.apply(operation);
    }
}

impl be_block_content::Merge for Logbook {
    fn merge3(base: &Self, ours: &Self, theirs: &Self) -> be_block_commit::MergeResult<Self> {
        match CounterContent::merge3(&base.counter, &ours.counter, &theirs.counter) {
            be_block_commit::MergeResult::Clean(counter) => {
                be_block_commit::MergeResult::Clean(Self {
                    counter,
                    said: Vec::new(),
                })
            }
            be_block_commit::MergeResult::Conflicted { value, conflicts } => {
                be_block_commit::MergeResult::Conflicted {
                    value: Self {
                        counter: value,
                        said: Vec::new(),
                    },
                    conflicts,
                }
            }
        }
    }
}

impl be_block_content::LogFold for Logbook {
    fn fold(&mut self, item: &be_block_content::LogItem) {
        let said = item
            .payload
            .as_deref()
            .map_or("(redacted)".to_owned(), |payload| {
                String::from_utf8_lossy(payload).into_owned()
            });
        self.said.push(said);
    }
}

fn logbook_module() -> Module {
    Module::new(vec![Registration::of::<Logbook>().log::<Logbook>()])
}

fn prose_module() -> Module {
    Module::new(vec![Registration::of::<ProseContent>()])
}

fn prose_with_undo_module() -> Module {
    Module::new(vec![
        Registration::of::<ProseContent>().undo::<ProseContent>(),
    ])
}

fn file_module() -> Module {
    Module::new(vec![Registration::of::<FileContent>()])
}

fn folder_module() -> Module {
    Module::new(vec![Registration::of::<FolderContent>()])
}

fn add(text: &str) -> Edit {
    Checklist::add(text).1
}

fn texts(content: &ChecklistContent) -> Vec<String> {
    content
        .root()
        .items
        .iter()
        .map(|item| item.text.clone())
        .collect()
}

fn count(content: &CounterContent) -> i64 {
    content.root().count.get()
}

/// The run a block's order starts in on the simulated server.
const FIRST: Run = Run {
    order: 0,
    number: 0,
};

/// Whether a journal holds exactly what a seal holds: its base is at or before the seal's
/// sequence, and it reaches the seal's last entry. `entries` are each entry's sequence, in
/// order. A journal with no entry through the seal holds nothing of it, unless its base is the
/// seal's sequence.
fn reaches_seal(base_sequence: u64, entries: impl IntoIterator<Item = u64>, through: u64) -> bool {
    base_sequence <= through
        && (base_sequence == through || entries.into_iter().any(|sequence| sequence == through))
}

struct Stored {
    parents: Vec<CommitId>,
    bytes: Vec<u8>,
    manifest: be_lib_parts::Manifest,
    /// How far the order reaches, and its run, where a replica sealed it.
    sealed_through: Option<(u64, Run)>,
    /// Whether the order it was sealed through was numbered on its device alone.
    sealed_offline: bool,
}

const SEALING: Uuid = Uuid::from_u128(0x5ea1);

fn vault() -> be_block_store::Vault<be_block_store::MemoryStore> {
    let keys = be_block_store::Keyring::new();
    keys.insert(
        SEALING,
        be_block_store::ContentKey::from_bytes([7; 32]),
        uuid::Uuid::nil(),
    );
    be_block_store::Vault::new(be_block_store::MemoryStore::new(), keys)
        .with_chunker(be_lib_parts::ChunkerConfig::SMALL)
}

struct Lone {
    executor: Executor,
    host: Connection,
}

impl Lone {
    fn new(module: &Module) -> Self {
        Self {
            executor: module.executor(),
            host: Connection::new(Side::Host),
        }
    }

    fn exchange(&mut self) -> (Vec<Call>, Vec<(OpId, Outcome)>) {
        let mut calls = Vec::new();
        let mut completed = Vec::new();
        let mut outbound = Vec::new();
        self.executor
            .step(self.host.take_outbound(), &mut outbound)
            .unwrap();
        for frame in outbound {
            self.host.receive(&frame).unwrap();
        }
        while let Some(event) = self.host.next_event() {
            match event {
                Incoming::Started(started) => calls.extend(Call::accept(&mut self.host, started)),
                Incoming::Completed { op, outcome } => completed.push((op, outcome)),
                Incoming::Yielded { .. }
                | Incoming::Canceled { .. }
                | Incoming::Credited { .. } => {}
            }
        }
        (calls, completed)
    }
}

fn opening(
    client: ClientId,
    head: Option<CommitId>,
    session: be_block_protocol::SessionState,
) -> Opening {
    Opening {
        block: BLOCK,
        content_type: Uuid::nil(),
        organization: ORGANIZATION,
        account: Uuid::nil(),
        client,
        tag: TAG,
        origin: client,
        numbering: Default::default(),
        kept_on: None,
        kept_submitted: 0,
        unanswered: Vec::new(),
        carried: Vec::new(),
        head,
        session,
        journal: None,
        starts_over: false,
        first_run: FIRST,
        journal_kept: false,
        commits_kept: be_sdk_type_api::KeptCommits::None,
        refused_commits: Vec::new(),
        server_head: None,
        sealed_head: None,
        epoch: 0,
        shown: Default::default(),
        restart_limit: None,
    }
}

type LateSeal = (usize, CommitId, Option<CommitId>, u64, Run, Option<Vec<u8>>);

struct Device {
    client: ClientId,
    /// What its replica's submissions name it, kept across reopenings, new for each opening.
    origin: u64,
    /// How its local edits are numbered across the openings of its replica
    /// (`opening.numbering`): the simulated host gives none of those the order held again.
    numbering: be_block_session::Numbering,
    /// The edits its editors sent that the order did not hold as its replica last opened, given
    /// again at each opening once `keeps_edits`.
    kept: Vec<(EditorId, FromEditor)>,
    /// What those were made on, and what they became as its replica carried them onto it, as the
    /// host keeps them (`host.keep-carried`): given each opening with them.
    made_on: be_block_session::Positions,
    carried: Vec<be_sdk_type_api::CarriedEdit>,
    /// How often it was told those.
    told_carried: usize,
    /// Whether its account may edit the block; a viewer's is not, which the server holds it to.
    may_edit: bool,
    module: Option<Module>,
    executor: Option<Executor>,
    host: Connection,
    clock: Watch<u64>,
    replica: Option<Replica>,
    sleeping: Vec<(u64, Reply<()>)>,
    tag: SessionTag,
    status: Status,
    history: (bool, bool),
    undo: UndoState,
    described: Option<Description>,
    /// The step of the simulation (`Sim::steps`) it last described its content in, and the one
    /// it last sent an editor a snapshot in.
    described_at: usize,
    shown_at: usize,
    wake: Option<u64>,
    released: bool,
}

struct Sim<C: LiveEdit + Clone + Default> {
    now: u64,
    /// How many steps the devices' modules took.
    steps: usize,
    commits: BTreeMap<CommitId, Stored>,
    vault: be_block_store::Vault<be_block_store::MemoryStore>,
    head: Option<CommitId>,
    /// The session's membership, as the server writes it.
    lease: SessionState,
    devices: Vec<Device>,
    editors: BTreeMap<(usize, EditorId), EditorMirror<C>>,
    received: BTreeMap<(usize, EditorId), Vec<ToEditor>>,
    /// Editors not hearing yet: what reaches them waits here until `hear`, as messages still
    /// on their way would.
    unheard: BTreeMap<(usize, EditorId), Vec<ToEditor>>,
    /// What each editor sent its replica, in order.
    from_editors: BTreeMap<(usize, EditorId), Vec<FromEditor>>,
    queue: VecDeque<(usize, Vec<u8>)>,
    replies: BTreeMap<(usize, OpId), Outcome>,
    publishes: usize,
    rejections: usize,
    conflicts: Vec<(usize, CommitId, CommitId, usize)>,
    errors: Vec<(usize, String)>,
    quiet: bool,
    stalled: bool,
    /// Stashes wait until `unstall`.
    stash_stalled: bool,
    /// Part reads wait (held) until `unstall`, so a merge by parts is pending.
    read_stalled: bool,
    /// Loads wait until `unstall`, as a replica opening on a slow read does.
    load_stalled: bool,
    /// How often each device's replica asked the host to resume its session.
    resumed: Vec<usize>,
    /// What the host answers a resumed session with is on its way until `unstall`.
    stalled_resumes: bool,
    held_resumes: Vec<(usize, Reply<Result<Resume, String>>, Resume)>,
    /// The next resume is answered by a host yet to note that the session ended, though it
    /// numbers submissions offline already.
    end_unnoted: bool,
    /// Submissions wait until `unstall`.
    stalled_submits: bool,
    /// Holds the submissions of this device alone, as `stalled_submits` holds every device's.
    stalled_from: Option<usize>,
    /// Appends to the log wait until `unstall`.
    stalled_appends: bool,
    /// A released replica leaves its module running, as a host's does, for the block to open
    /// again in it under a new replica (`open_in_module`).
    keeps_modules: bool,
    /// The largest submission the server takes (`MAX_RELAY_BYTES` in be-server): a larger one
    /// fails.
    largest_submission: usize,
    /// The largest session state a journal's base carries (`MAX_BASE_STATE_BYTES` in
    /// be-server): a seal carrying a larger one fails.
    largest_base_state: usize,
    /// The parts the journal's base names (`JournalBase::parts`), as the last seal or rebase
    /// that started it said.
    base_parts: Vec<be_sdk_type_api::PartRef>,
    /// What the next `reopen` is told the host submitted for the device's origin
    /// (`opening.kept-submitted`).
    kept_submitted: u64,
    /// Whether a replica opened joins before it is given what was kept (the host's `withheld`):
    /// one in a new module is given it only as it is opened again.
    withholds: bool,
    /// Every opening is given again the edits the order lacks, as a host gives them.
    keeps_edits: bool,
    /// What the next `open` or `reopen` gives the replica again of what its editors sent before.
    given_again: Vec<(EditorId, FromEditor)>,
    /// The undos and redos it is given again after those.
    steps_again: Vec<Change>,
    /// Submissions are numbered as a device offline numbers them: in its own order, which the
    /// server lacks, answered as kept and heard by the device alone.
    offline_submits: bool,
    /// The server's order.
    order: Sequencer,
    /// The order a device keeps offline (`offline_submits`), from where the server's stood.
    offline_order: Option<Sequencer>,
    /// How many submissions it numbered.
    numbered: usize,
    /// Commits are published to the device's outbox alone, not to the server.
    kept_publishes: bool,
    held: Vec<(usize, Call)>,
    deaf: BTreeSet<usize>,
    largest_relay: usize,
    /// What each device sent its peers, in order: (device, bytes).
    sent: Vec<(usize, Vec<u8>)>,
    part_reads: usize,
    parts_put: usize,
    /// The bytes written to each part writer a device made, until it is dropped.
    writers: BTreeMap<(usize, OpId), Vec<u8>>,
    fail_puts: usize,
    fail_reads: usize,
    /// Loads answered `LoadError::NotYet`, as a host answers one of a commit not to be had yet.
    not_yet_loads: usize,
    /// A commit whose every load is answered so.
    not_yet_commit: Option<CommitId>,
    /// Asks what to resume from answered with an error.
    fail_resumes: usize,
    /// Asks what to resume from answered with that the head moved meanwhile.
    moved_resumes: usize,
    /// Publishes answered with an error, as a device's seal fails offline when its block's key
    /// is not on it; and how many were.
    fail_publishes: usize,
    failed_publishes: usize,
    /// Every publish is answered as one the server will never take, counted among those that
    /// failed.
    refuse_publishes: bool,
    /// The host cannot combine heads that diverged (`Resume::Uncombined`).
    uncombined: bool,
    /// How often it was asked how heads relate.
    resumes: usize,
    largest_written: usize,
    written: u64,
    journal: Option<Journal>,
    /// A seal or trim leaves the journal where it was, as a server that lost its rebase does:
    /// the journal stays on an earlier seal.
    lose_rebases: bool,
    /// Takes no trim that comes with no new commit, as the server does once the head moved.
    refuse_trims: bool,
    /// While some, the seals the devices are yet to be told of (`tell_late_seals`): each device,
    /// and what `replica.sealed` tells it.
    late_seals: Option<Vec<LateSeal>>,
    /// The devices whose replicas asked to be opened again (`host.rejoin`).
    rejoins: VecDeque<usize>,
    /// They stay as they are until this ends.
    stalled_rejoins: bool,
    journal_tag: SessionTag,
    /// The order's last number as the run it is in began, below which no seal of it is taken.
    run_starts: u64,
    /// The block's signed log, as the server numbers and stamps it: each device's client is its
    /// author, and every entry verified.
    log: Vec<be_block_content::LogItem>,
    make: fn() -> Module,
}

impl<C: LiveEdit + Clone + Default> Sim<C> {
    fn new(devices: usize, make: fn() -> Module) -> Self {
        Self {
            now: 1_000,
            steps: 0,
            commits: BTreeMap::new(),
            vault: vault(),
            head: None,
            lease: SessionState::default(),
            devices: (0..devices)
                .map(|index| Device {
                    client: index as ClientId + 1,
                    origin: 0,
                    numbering: Default::default(),
                    kept: Vec::new(),
                    made_on: Default::default(),
                    carried: Vec::new(),
                    told_carried: 0,
                    may_edit: true,
                    module: None,
                    executor: None,
                    host: Connection::new(Side::Host),
                    clock: Watch::default(),
                    replica: None,
                    sleeping: Vec::new(),
                    tag: TAG,
                    status: Status::default(),
                    history: (false, false),
                    undo: UndoState {
                        can_undo: false,
                        can_redo: false,
                        restarted_at: None,
                        lost_edits: None,
                    },
                    described: None,
                    described_at: 0,
                    shown_at: 0,
                    wake: None,
                    released: false,
                })
                .collect(),
            editors: BTreeMap::new(),
            received: BTreeMap::new(),
            unheard: BTreeMap::new(),
            from_editors: BTreeMap::new(),
            queue: VecDeque::new(),
            replies: BTreeMap::new(),
            publishes: 0,
            rejections: 0,
            conflicts: Vec::new(),
            errors: Vec::new(),
            quiet: false,
            stalled: false,
            stash_stalled: false,
            read_stalled: false,
            load_stalled: false,
            resumed: vec![0; devices],
            stalled_resumes: false,
            held_resumes: Vec::new(),
            end_unnoted: false,
            stalled_submits: false,
            stalled_from: None,
            stalled_appends: false,
            keeps_modules: false,
            largest_submission: usize::MAX,
            largest_base_state: usize::MAX,
            base_parts: Vec::new(),
            kept_submitted: 0,
            withholds: false,
            keeps_edits: false,
            given_again: Vec::new(),
            steps_again: Vec::new(),
            offline_submits: false,
            order: Sequencer::starting(0),
            offline_order: None,
            numbered: 0,
            kept_publishes: false,
            held: Vec::new(),
            deaf: BTreeSet::new(),
            largest_relay: 0,
            sent: Vec::new(),
            part_reads: 0,
            parts_put: 0,
            writers: BTreeMap::new(),
            fail_puts: 0,
            fail_reads: 0,
            not_yet_loads: 0,
            not_yet_commit: None,
            fail_resumes: 0,
            moved_resumes: 0,
            fail_publishes: 0,
            failed_publishes: 0,
            refuse_publishes: false,
            uncombined: false,
            resumes: 0,
            largest_written: 0,
            written: 0,
            journal: None,
            lose_rebases: false,
            refuse_trims: false,
            late_seals: None,
            rejoins: VecDeque::new(),
            stalled_rejoins: false,
            journal_tag: TAG,
            run_starts: 0,
            log: Vec::new(),
            make,
        }
    }

    fn open_devices(&self) -> Vec<usize> {
        (0..self.devices.len())
            .filter(|device| self.devices[*device].module.is_some())
            .collect()
    }

    fn device_of(&self, client: ClientId) -> Option<usize> {
        self.devices
            .iter()
            .position(|device| device.client == client && device.module.is_some())
    }

    fn to<R>(&mut self, device: usize, call: impl FnOnce(&mut Connection) -> R) -> R {
        let result = call(&mut self.devices[device].host);
        for frame in self.devices[device].host.take_outbound() {
            self.queue.push_back((device, frame));
        }
        result
    }

    fn with_clock(&mut self, device: usize, call: impl FnOnce(&mut Watch<u64>, &mut Connection)) {
        let mut clock = std::mem::take(&mut self.devices[device].clock);
        self.to(device, |host| call(&mut clock, host));
        self.devices[device].clock = clock;
    }

    fn with_replica<R>(
        &mut self,
        device: usize,
        call: impl FnOnce(Replica, &mut Connection) -> R,
    ) -> R {
        let replica = self.devices[device]
            .replica
            .expect("the device has the block open");
        self.to(device, |host| call(replica, host))
    }

    /// What a replica opening at `head` loads, as `be_block_type_host::journal_for` gives it:
    /// the journal on `head`, or, when `head` is a seal made on the journal's base that the
    /// journal reaches (`reaches_seal`), the journal on that base, which it loads first, then
    /// takes `head` as its sealed head.
    fn journal_on(
        &self,
        head: Option<CommitId>,
    ) -> (
        Option<Journal>,
        Option<CommitId>,
        Option<be_sdk_type_api::SealedHead>,
    ) {
        let journal = self.journal.clone();
        if journal
            .as_ref()
            .is_some_and(|journal| journal.base.commit == head)
        {
            return (journal, head, None);
        }
        let sealed = head.and_then(|commit| {
            let stored = self.commits.get(&commit)?;
            let parent = match stored.parents.as_slice() {
                [] => None,
                [parent] => Some(*parent),
                _ => return None,
            };
            Some((commit, parent, stored.sealed_through?))
        });
        match (journal, sealed) {
            (Some(journal), Some((commit, parent, (through, run))))
                if journal.base.commit == parent
                    && journal.run == run
                    && reaches_seal(
                        journal.base.sequence,
                        journal.entries.iter().map(|entry| entry.sequence),
                        through,
                    ) =>
            {
                (
                    Some(journal),
                    parent,
                    Some(be_sdk_type_api::SealedHead { commit, through }),
                )
            }
            // The journal is on an earlier commit: the replica opens on it, as the order goes
            // on from there, and hears of the head after.
            (Some(journal), _) => {
                let base = journal.base.commit;
                (Some(journal), base, None)
            }
            (None, _) => (None, head, None),
        }
    }

    fn open(&mut self, device: usize) {
        self.open_at(device, self.head);
    }

    fn open_at(&mut self, device: usize, local: Option<CommitId>) {
        let client = self.devices[device].client;
        let module = (self.make)();
        let held = &mut self.devices[device];
        held.executor = Some(module.executor());
        held.module = Some(module);
        held.host = Connection::new(Side::Host);
        held.clock = Watch::default();
        held.sleeping.clear();
        held.released = false;
        // As a host keeps one origin per device and block, opening again goes on numbering
        // after what the order holds of the device's edits.
        if held.origin == 0 {
            held.origin = (client << 32) + 1;
        } else {
            self.give_up_held(device);
            let held = &mut self.devices[device];
            // Those kept are given again first.
            let given = held.kept.len() as u64;
            match self.keeps_edits {
                true => self.given_again = held.kept.clone(),
                false => held.kept.clear(),
            }
            held.numbering = std::mem::take(&mut held.numbering).next_run(given);
        }
        let may_edit = self.devices[device].may_edit;
        let tag = Hash::from_bytes(self.devices[device].tag.0);
        self.lease.write(
            self.order.sequence,
            client,
            MembershipChange::Joined(JoinedParticipant { tag, may_edit }),
        );
        self.to(device, |host| be_sdk_type_api::replicas::embed::start(host));
        self.settle();
        let (journal, local, sealed_head) = self.journal_on(local);
        let settles_on = sealed_head.as_ref().map(|sealed| sealed.commit);
        let (journal, starts_over) = self.handed_over(device, journal, local);
        let given = !self.given_again.is_empty();
        let held = &mut self.devices[device];
        if !given {
            held.made_on = be_block_session::Positions {
                commit: local,
                restarts: 0,
            };
            held.carried.clear();
        }
        let opening = Opening {
            content_type: C::CONTENT_TYPE,
            tag: held.tag,
            origin: held.origin,
            numbering: held.numbering.clone(),
            journal,
            starts_over,
            sealed_head,
            kept_on: given.then_some(held.made_on),
            carried: held.carried.clone(),
            ..opening(client, local, self.lease.clone())
        };
        let replica = self.to(device, |host| Replica::new(host, opening));
        self.devices[device].replica = Some(replica);
        match self.withholds {
            true => self.given_again.clear(),
            false => {
                self.give_again(device, &[]);
                self.with_replica(device, |replica, host| replica.all_resent(host));
            }
        }
        if let Some(head) = self.head
            && local != self.head
            && settles_on != self.head
        {
            self.with_replica(device, |replica, host| replica.head_moved(host, head));
        }
        self.lease_changed(Some(device));
        self.settle();
    }

    /// Opens the device's block in a module started again while its session goes on, as a host
    /// does: with no journal and none of what was kept, until it joined and is opened again.
    fn open_until_it_joins(&mut self, device: usize, editor: EditorId) {
        let journal = self.journal.take();
        self.withholds = true;
        self.open(device);
        self.attach(device, editor, true);
        self.withholds = false;
        self.journal = journal;
        self.reopen(device);
    }

    /// Opens the block again under a new replica in the module its released one ran in
    /// (`keeps_modules`), as a host opens a block closed a moment ago.
    fn open_in_module(&mut self, device: usize) {
        let client = self.devices[device].client;
        let held = &mut self.devices[device];
        assert!(
            held.released && held.module.is_some(),
            "the replica was released"
        );
        held.released = false;
        held.numbering.give_up(held.status.journaled_taken);
        let may_edit = self.devices[device].may_edit;
        let tag = Hash::from_bytes(self.devices[device].tag.0);
        self.lease.write(
            self.order.sequence,
            client,
            MembershipChange::Joined(JoinedParticipant { tag, may_edit }),
        );
        let (journal, local, sealed_head) = self.journal_on(self.head);
        let opening = Opening {
            content_type: C::CONTENT_TYPE,
            tag: self.devices[device].tag,
            origin: self.devices[device].origin,
            numbering: self.devices[device].numbering.clone(),
            journal,
            sealed_head,
            ..opening(client, local, self.lease.clone())
        };
        let replica = self.to(device, |host| Replica::new(host, opening));
        self.devices[device].replica = Some(replica);
        self.with_replica(device, |replica, host| replica.all_resent(host));
        self.lease_changed(Some(device));
        self.settle();
    }

    /// Starts the device's replica over on the head and the journal on it, as a host does after
    /// it reconnects, and attaches its editors again.
    fn reopen(&mut self, device: usize) {
        self.give_up_held(device);
        if self.keeps_edits {
            self.given_again = self.devices[device].kept.clone();
        }
        self.start_over(device);
    }

    /// Opens the device's replica as after a stop that lost the last `lost` of its edits: the
    /// rest are given again, and those typed since are numbered in a run of their own.
    fn reopen_after_stop(&mut self, device: usize, lost: usize) {
        self.give_up_held(device);
        let held = &mut self.devices[device];
        held.kept.truncate(held.kept.len().saturating_sub(lost));
        let given = held.kept.len() as u64;
        held.numbering = std::mem::take(&mut held.numbering).next_run(given);
        self.given_again = held.kept.clone();
        self.start_over(device);
    }

    /// Lets go of the device's edits the order holds, which are given no more.
    fn give_up_held(&mut self, device: usize) {
        let held = &mut self.devices[device];
        let journaled = held.status.journaled_taken;
        held.numbering.give_up(journaled);
        held.kept.drain(..held.kept.len().min(journaled as usize));
        held.status.journaled_taken = 0;
        let gone = held.numbering.number(0);
        held.carried.retain(|carried| carried.through > gone);
    }

    /// `journal` as a host hands it to the device's replica opening on `local`, and whether that
    /// starts the order over: one by another build comes without its entries, lost if it held any.
    fn handed_over(
        &self,
        device: usize,
        journal: Option<Journal>,
        local: Option<CommitId>,
    ) -> (Option<Journal>, bool) {
        let starts_over = journal.is_some() && self.journal_tag != self.devices[device].tag;
        let tag = Hash::from_bytes(self.devices[device].tag.0);
        let journal = journal.map(|journal| match starts_over {
            false => journal,
            true => Journal {
                tag,
                run: journal.run,
                base: JournalBase {
                    commit: local,
                    sequence: journal
                        .entries
                        .last()
                        .map_or(journal.base.sequence, |entry| entry.sequence),
                    state: crate::wire::BaseState::decode(&journal.base.state)
                        .map(|state| crate::wire::BaseState {
                            content: Vec::new(),
                            part: None,
                            ..state
                        })
                        .unwrap_or_default()
                        .encode(),
                    parts: Vec::new(),
                },
                lost: journal.lost || !journal.entries.is_empty(),
                entries: Vec::new(),
            },
        });
        (journal, starts_over)
    }

    fn start_over(&mut self, device: usize) {
        let client = self.devices[device].client;
        let (journal, head, sealed_head) = self.journal_on(self.head);
        let (journal, starts_over) = self.handed_over(device, journal, head);
        let held = &self.devices[device];
        let tells = held.status.undo.is_some() || !self.given_again.is_empty();
        let opening = Opening {
            content_type: C::CONTENT_TYPE,
            tag: self.devices[device].tag,
            origin: self.devices[device].origin,
            numbering: self.devices[device].numbering.clone(),
            kept_submitted: std::mem::take(&mut self.kept_submitted),
            carried: held.carried.clone(),
            kept_on: tells.then_some(held.made_on),
            journal,
            starts_over,
            sealed_head,
            epoch: self.devices[device].status.epoch + 1,
            ..opening(client, head, self.lease.clone())
        };
        self.with_replica(device, |replica, host| replica.reopen(host, opening));
        let editors: Vec<EditorId> = self
            .editors
            .keys()
            .filter(|(on, _)| *on == device)
            .map(|(_, editor)| *editor)
            .collect();
        for editor in &editors {
            // The journal holds what each editor was told landed, as the host would count it.
            let acknowledged = self.editors[&(device, *editor)].acknowledged();
            self.with_replica(device, |replica, host| {
                replica.attach(host, *editor, true, acknowledged)
            });
        }
        if self.withholds {
            self.settle();
        }
        self.give_again(device, &editors);
        self.with_replica(device, |replica, host| {
            for editor in editors {
                replica.resent(host, editor);
            }
            replica.all_resent(host);
        });
        self.settle();
    }

    /// Gives the device's replica what was kept of its edits (`given_again`), as the host does
    /// between attaching the editors and `resent`: those of editors gone since, all but
    /// `attached`, from editors attached for as long.
    fn give_again(&mut self, device: usize, attached: &[EditorId]) {
        let now = self.now;
        let again = std::mem::take(&mut self.given_again);
        let steps = std::mem::take(&mut self.steps_again);
        let mut departed: BTreeSet<EditorId> = again.iter().map(|(from, _)| *from).collect();
        departed.retain(|editor| !attached.contains(editor));
        self.with_replica(device, |replica, host| {
            for editor in &departed {
                replica.attach(host, *editor, true, 0);
            }
        });
        for (editor, message) in again {
            self.with_replica(device, |replica, host| {
                replica.message(host, Endpoint::Editor(editor), message.encode(), now);
            });
        }
        self.with_replica(device, |replica, host| {
            for step in steps {
                let _ = replica.change(host, step);
            }
            for editor in &departed {
                replica.detach(host, *editor);
            }
        });
    }

    fn follow_lacking(&mut self, device: usize, editor: EditorId) {
        self.send_from_editor(device, editor, FromEditor::FollowLacking);
        self.settle();
    }

    fn lacking(&self, device: usize, editor: EditorId) -> usize {
        self.editors[&(device, editor)].lacking().len()
    }

    fn attach(&mut self, device: usize, editor: EditorId, editable: bool) {
        self.editors
            .insert((device, editor), EditorMirror::default());
        self.with_replica(device, |replica, host| {
            replica.attach(host, editor, editable, 0);
        });
        if !self.withholds {
            self.with_replica(device, |replica, host| replica.resent(host, editor));
        }
        self.settle();
    }

    fn detach(&mut self, device: usize, editor: EditorId) {
        self.with_replica(device, |replica, host| replica.detach(host, editor));
    }

    /// An edit `editor` makes in its gesture 0 while that is open (`gesture`), or outside any.
    fn operate(&mut self, device: usize, editor: EditorId, operation: C::Op) {
        let open = self.editors[&(device, editor)].gesture_open(0);
        self.operate_in(device, editor, open.then_some(0), operation);
    }

    /// An edit `editor` makes in its gesture `gesture`, or outside any: whether its mirror
    /// sent it, which it does not in a gesture the replica ended.
    fn operate_in(
        &mut self,
        device: usize,
        editor: EditorId,
        gesture: Option<u64>,
        operation: C::Op,
    ) -> bool {
        let mirror = self
            .editors
            .get_mut(&(device, editor))
            .expect("the editor is attached");
        assert!(mirror.is_loaded(), "an editor operates once it has content");
        let Some(message) = mirror.operate(gesture, operation) else {
            return false;
        };
        self.send_from_editor(device, editor, message);
        true
    }

    /// Begins or ends `editor`'s gesture 0.
    fn gesture(&mut self, device: usize, editor: EditorId, gesture: Gesture) {
        self.gesture_in(device, editor, 0, gesture);
    }

    /// Begins or ends `editor`'s gesture `id`, as its mirror sends it: an end of one the
    /// replica ended is not sent.
    fn gesture_in(&mut self, device: usize, editor: EditorId, id: u64, gesture: Gesture) {
        let message = self
            .editors
            .get_mut(&(device, editor))
            .expect("the editor is attached")
            .gesture(id, gesture);
        if let Some(message) = message {
            self.send_from_editor(device, editor, message);
        }
    }

    fn break_step(&mut self, device: usize, editor: EditorId) {
        self.send_from_editor(device, editor, FromEditor::Break);
    }

    /// Holds what reaches `editor` until `hear`, as messages still on their way.
    fn deafen(&mut self, device: usize, editor: EditorId) {
        self.unheard.entry((device, editor)).or_default();
    }

    /// Gives `editor` what it was sent while deaf, and sends what its mirror answers.
    fn hear(&mut self, device: usize, editor: EditorId) {
        for message in self.unheard.remove(&(device, editor)).unwrap_or_default() {
            let answer = self
                .editors
                .get_mut(&(device, editor))
                .and_then(|mirror| mirror.receive(message));
            if let Some(answer) = answer {
                self.send_from_editor(device, editor, answer);
            }
        }
        self.settle();
    }

    /// What `editor` on `device` sent its replica, in order.
    fn sent_from(&self, device: usize, editor: EditorId) -> Vec<FromEditor> {
        self.from_editors
            .get(&(device, editor))
            .cloned()
            .unwrap_or_default()
    }

    fn send_from_editor(&mut self, device: usize, editor: EditorId, message: FromEditor) {
        self.from_editors
            .entry((device, editor))
            .or_default()
            .push(message.clone());
        self.devices[device].kept.push((editor, message.clone()));
        let now = self.now;
        self.with_replica(device, |replica, host| {
            replica.message(host, Endpoint::Editor(editor), message.encode(), now)
        });
    }

    fn answered(&mut self, device: usize, op: OpId) -> Outcome {
        self.settle();
        self.replies
            .remove(&(device, op))
            .expect("every request is answered")
    }

    fn change(&mut self, device: usize, change: Change) -> bool {
        self.changed(device, change) != Changed::Not
    }

    fn changed(&mut self, device: usize, change: Change) -> Changed {
        let ticket = self.with_replica(device, |replica, host| replica.change(host, change));
        let outcome = self.answered(device, ticket.op());
        ticket.decode(outcome).expect("a change is answered")
    }

    /// Has the device replace all with `content`, waiting for no answer.
    fn replace(&mut self, device: usize, content: &C) {
        let bytes = content.encode();
        let restores = false;
        self.with_replica(device, |replica, host| {
            replica.change(host, Change::Replace { bytes, restores })
        });
    }

    fn content(&mut self, device: usize) -> C {
        let ticket = self.with_replica(device, |replica, host| replica.content(host));
        let outcome = self.answered(device, ticket.op());
        let bytes = ticket
            .decode(outcome)
            .expect("content is answered")
            .expect("the replica is readable");
        C::decode(&bytes).unwrap()
    }

    fn mirror(&self, device: usize, editor: EditorId) -> &C {
        self.editors[&(device, editor)]
            .content()
            .expect("the editor was sent its content")
    }

    /// The entries of the block's log `editor` holds, in order.
    fn mirror_log(&self, device: usize, editor: EditorId) -> Vec<be_block_content::LogItem> {
        self.editors[&(device, editor)].log().cloned().collect()
    }

    fn take_received(&mut self, device: usize, editor: EditorId) -> Vec<ToEditor> {
        self.received.remove(&(device, editor)).unwrap_or_default()
    }

    fn head_content(&self) -> C {
        match self.head {
            Some(head) => C::decode(&self.commits[&head].bytes).unwrap(),
            None => C::default(),
        }
    }

    fn claim(&mut self, device: usize) {
        self.with_replica(device, |replica, host| replica.claim(host));
    }

    fn close(&mut self, device: usize) {
        self.with_replica(device, |replica, host| replica.resource_drop(host));
        self.settle();
    }

    fn crash(&mut self, device: usize) {
        self.devices[device].module = None;
        self.devices[device].executor = None;
        self.queue.retain(|(to, _)| *to != device);
        let client = self.devices[device].client;
        self.lease
            .write(self.order.sequence, client, MembershipChange::Left);
        self.lease_changed(Some(device));
        self.settle();
    }

    fn advance(&mut self, milliseconds: u64) {
        self.now += milliseconds;
        let now = self.now;
        for device in self.open_devices() {
            self.wake(device, now);
        }
        self.settle();
    }

    /// Yields `device` the clock at `now` and ends the sleeps due by then.
    fn wake(&mut self, device: usize, now: u64) {
        self.with_clock(device, |clock, host| clock.change(host, |_| now));
        let held = std::mem::take(&mut self.devices[device].sleeping);
        let (due, waiting): (Vec<_>, Vec<_>) = held.into_iter().partition(|(at, _)| *at <= now);
        self.devices[device].wake = waiting.iter().map(|(at, _)| *at).min();
        self.devices[device].sleeping = waiting;
        for (_, reply) in due {
            self.to(device, |host| reply.send(host, &()));
        }
    }

    /// Wakes each device a sleep of which is due, and says whether any was.
    fn wake_due(&mut self) -> bool {
        let now = self.now;
        let due: Vec<usize> = self
            .open_devices()
            .into_iter()
            .filter(|device| self.devices[*device].wake.is_some_and(|at| at <= now))
            .collect();
        for device in &due {
            self.wake(*device, now);
        }
        !due.is_empty()
    }

    fn write(&mut self, bytes: Vec<u8>, parents: Vec<CommitId>) -> CommitId {
        self.write_parts(be_block_content::Part::from(bytes), parents)
    }

    fn write_parts(
        &mut self,
        parts: be_block_content::Part<'_>,
        parents: Vec<CommitId>,
    ) -> CommitId {
        let manifest = self.vault.write(SEALING, C::CONTENT_TYPE, parts).unwrap();
        self.commit(manifest, parents)
    }

    fn commit(&mut self, manifest: be_lib_parts::Manifest, parents: Vec<CommitId>) -> CommitId {
        self.written += 1;
        let bytes = self.vault.read(&manifest).unwrap();
        let id = CommitId::from_hash(Hash::of_parts(&[&bytes, &self.written.to_be_bytes()]));
        self.commits.insert(
            id,
            Stored {
                parents,
                bytes,
                manifest,
                sealed_through: None,
                sealed_offline: false,
            },
        );
        id
    }

    fn publish_elsewhere(&mut self, content: &C) -> CommitId {
        let head = self.write_parts(content.parts(), self.head.into_iter().collect());
        self.head = Some(head);
        if !self.quiet {
            self.moved(head, None);
        }
        self.settle();
        head
    }

    fn moved(&mut self, head: CommitId, publisher: Option<usize>) {
        for device in self.open_devices() {
            if Some(device) == publisher {
                continue;
            }
            self.with_replica(device, |replica, host| replica.head_moved(host, head));
        }
    }

    fn lease_changed(&mut self, except: Option<usize>) {
        let session = self.lease.clone();
        for device in self.open_devices() {
            if Some(device) == except {
                continue;
            }
            let session = session.clone();
            self.with_replica(device, |replica, host| replica.lease(host, session));
        }
    }

    /// The journal starts from `base` in `run`, which `device` sealed over `on`, as the server
    /// trims it; every participant hears of it (`replica.sealed`).
    fn trim(&mut self, device: usize, run: Run, base: JournalBase, on: Option<CommitId>) {
        let sealed = base.commit.map(|commit| (commit, base.sequence));
        let known = self.journal.as_ref().is_some_and(|journal| {
            journal.run == run && journal.base.commit == on && !journal.base.state.is_empty()
        });
        let state = (!known).then(|| base.state.clone());
        if !self.lose_rebases {
            self.rebase(device, run, base);
        }
        let Some((commit, through)) = sealed else {
            return;
        };
        for to in self.open_devices() {
            if !self.deaf.contains(&to) {
                let state = state.clone();
                match &mut self.late_seals {
                    Some(late) => late.push((to, commit, on, through, run, state)),
                    None => {
                        self.with_replica(to, |replica, host| {
                            replica.sealed(host, commit, on, through, run, state)
                        });
                    }
                }
            }
        }
    }

    /// Tells every device the seals held back in `late_seals`.
    fn tell_late_seals(&mut self) {
        for (to, commit, on, through, run, state) in self.late_seals.take().unwrap_or_default() {
            self.with_replica(to, |replica, host| {
                replica.sealed(host, commit, on, through, run, state)
            });
        }
        self.settle();
    }

    /// The journal starts from `base` in `run`, which `device` sealed.
    fn rebase(&mut self, device: usize, run: Run, base: JournalBase) {
        // Another order's entries go: the holder could not have applied them.
        let other = self.other_order(device, run);
        let before = self.journal.as_ref().map(|journal| journal.run);
        let entries: Vec<_> = self
            .journal
            .take()
            .map(|journal| journal.entries)
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| !other && entry.sequence > base.sequence)
            .collect();
        if other || (entries.is_empty() && base.sequence < self.order.sequence) {
            self.order = Sequencer::starting(base.sequence);
        }
        self.run_starts = match before {
            Some(before) if before == run => self.run_starts.min(self.order.sequence),
            _ => self.order.sequence,
        };
        self.journal = Some(Journal {
            tag: Hash::from_bytes(self.devices[device].tag.0),
            run,
            base,
            entries,
            lost: false,
        });
        self.journal_tag = self.devices[device].tag;
    }

    /// Whether `device` counts another order in `run` than the server's journal.
    fn other_order(&self, device: usize, run: Run) -> bool {
        self.journal_tag != self.devices[device].tag
            || self
                .journal
                .as_ref()
                .is_some_and(|journal| journal.run.order != run.order)
    }

    fn settle(&mut self) {
        self.handle_frames();
        // As the host does, whose clock need not move for a sleep that is due.
        while self.wake_due() {
            self.handle_frames();
        }
        // Those that asked are opened again on the journal, as the host does once it joined.
        while !self.stalled_rejoins
            && let Some(device) = self.rejoins.pop_front()
        {
            if self.devices[device].replica.is_some() {
                self.reopen(device);
            }
        }
    }

    fn handle_frames(&mut self) {
        let mut handled = 0;
        while let Some((device, frame)) = self.queue.pop_front() {
            handled += 1;
            assert!(handled < 1_000_000, "the simulation never settled");
            let Some(executor) = self.devices[device].executor.as_ref() else {
                continue;
            };
            let mut outbound = Vec::new();
            self.steps += 1;
            executor.step(vec![frame], &mut outbound).unwrap();
            for frame in outbound {
                self.devices[device].host.receive(&frame).unwrap();
                while let Some(event) = self.devices[device].host.next_event() {
                    self.heard(device, event);
                }
            }
            if self.devices[device].released {
                if !self.keeps_modules {
                    self.devices[device].module = None;
                    self.devices[device].executor = None;
                }
                self.devices[device].replica = None;
                let client = self.devices[device].client;
                self.lease
                    .write(self.order.sequence, client, MembershipChange::Left);
                self.lease_changed(Some(device));
            }
        }
    }

    fn heard(&mut self, device: usize, event: Incoming) {
        match event {
            Incoming::Started(started) => {
                let call = self.to(device, |host| Call::accept(host, started));
                if let Some(call) = call {
                    self.act(device, call);
                }
            }
            Incoming::Completed { op, outcome } => {
                if self.devices[device].replica.map(Replica::op) == Some(op) {
                    self.devices[device].released = true;
                } else {
                    self.replies.insert((device, op), outcome);
                }
            }
            Incoming::Canceled { op } => {
                let held = std::mem::take(&mut self.devices[device].sleeping);
                let (canceled, waiting): (Vec<_>, Vec<_>) =
                    held.into_iter().partition(|(_, reply)| reply.op() == op);
                self.devices[device].sleeping = waiting;
                for (_, reply) in canceled {
                    self.to(device, |host| {
                        reply.fail(host, be_sdk_type_api::ops::OpError::Canceled)
                    });
                }
                // A part writer the device dropped ends.
                if self.writers.remove(&(device, op)).is_some() {
                    self.to(device, |host| {
                        host.complete(op, Outcome::Err(be_sdk_type_api::ops::OpError::Canceled))
                    });
                }
            }
            Incoming::Credited { .. } => self.with_clock(device, Watch::tell),
            Incoming::Yielded { .. } => {}
        }
    }

    fn kept(&self, unsaved: impl Fn(&C) -> bool) -> bool {
        let head = self.head.expect("there is a head");
        self.ancestors(head).into_iter().skip(1).any(|commit| {
            C::decode(&self.commits[&commit].bytes).is_ok_and(|content| unsaved(&content))
        })
    }

    fn ancestors(&self, from: CommitId) -> Vec<CommitId> {
        let mut seen = BTreeSet::new();
        let mut order = Vec::new();
        let mut queue = VecDeque::from([from]);
        while let Some(commit) = queue.pop_front() {
            if !seen.insert(commit) {
                continue;
            }
            order.push(commit);
            queue.extend(self.commits[&commit].parents.iter().copied());
        }
        order
    }

    /// The run and number a seal of the server's order holds it through.
    fn sealed(&self, commit: CommitId) -> Option<(u64, u64)> {
        let stored = &self.commits[&commit];
        let (through, run) = stored.sealed_through?;
        (!stored.sealed_offline).then_some((run.number, through))
    }

    /// The commit under the seals of the server's order `on` is the last of, or `on`
    /// (`be_block_commit::Ordered::from`).
    fn goes_on_from(&self, on: Option<CommitId>) -> Option<CommitId> {
        let mut at = on;
        while let Some(commit) = at
            && self.sealed(commit).is_some()
        {
            at = self.commits[&commit].parents.first().copied();
        }
        at
    }

    /// How far the entries a device holds are the server's.
    fn reach(&self) -> u64 {
        if self.offline_order.is_none() || self.end_unnoted {
            return u64::MAX;
        }
        self.journal.as_ref().map_or(0, |journal| {
            journal
                .entries
                .iter()
                .take_while(|entry| entry.received.is_some())
                .last()
                .map_or(journal.base.sequence, |entry| entry.sequence)
        })
    }

    /// As the host answers it (be-block-type-host's `resume`, then its `sealed_here`): the replica
    /// on `on` asks of `local`, that commit or a stash on it, which holds its order through
    /// `sealed` in its run. A replica that names the head it asks of (`counted` is none) is
    /// never answered with a seal.
    fn resume(
        &self,
        local: Option<CommitId>,
        on: Option<CommitId>,
        remote: Option<CommitId>,
        counted: Option<(u64, u64)>,
    ) -> Resume {
        let (local, remote) = match (local, remote) {
            (None, None) => return Resume::Empty,
            (Some(local), None) => return Resume::Publish { from: local },
            (local, Some(remote)) => (local, remote),
        };
        if local == Some(remote) {
            return Resume::UpToDate;
        }
        let theirs = self.ancestors(remote);
        let Some(local) = local.filter(|local| !theirs.contains(local)) else {
            let Some((sealed, run)) = counted else {
                return Resume::FastForward {
                    to: remote,
                    unanswered: Vec::new(),
                };
            };
            let reach = self.reach();
            let from = self.goes_on_from(on);
            let seal = theirs
                .into_iter()
                .filter(|commit| self.goes_on_from(Some(*commit)) == from)
                .filter_map(|commit| Some((self.sealed(commit)?, commit)))
                .filter(|((of, through), _)| *of == run && *through > sealed && *through <= reach)
                .max();
            return match seal {
                Some(((_, through), commit)) => Resume::Sealed {
                    commit,
                    through,
                    numbered_here: false,
                },
                None => Resume::FastForward {
                    to: remote,
                    unanswered: Vec::new(),
                },
            };
        };
        let ours = self.ancestors(local);
        if ours.contains(&remote) {
            return Resume::Publish { from: local };
        }
        let nearest = |of: &[CommitId], held: &[CommitId]| {
            let order = held.iter().filter_map(|commit| self.sealed(*commit)).max();
            of.iter().copied().find(|commit| {
                held.contains(commit)
                    || (self.sealed(*commit).is_some()
                        && self.sealed(*commit) <= order
                        && self
                            .goes_on_from(Some(*commit))
                            .is_none_or(|from| held.contains(&from)))
            })
        };
        let base = match (nearest(&ours, &theirs), nearest(&theirs, &ours)) {
            (Some(ours), Some(theirs)) if self.sealed(theirs) > self.sealed(ours) => Some(theirs),
            (ours, theirs) => ours.or(theirs),
        };
        Resume::Merge {
            base,
            ours: local,
            theirs: remote,
            unanswered: Vec::new(),
        }
    }

    fn act(&mut self, device: usize, call: Call) {
        let client = self.devices[device].client;
        match call {
            Call::Clock { stream } => {
                let now = self.now;
                self.with_clock(device, |clock, host| {
                    clock.hold(|_| now);
                    clock.opened(host, stream.op());
                });
            }
            Call::InStepAt { .. } | Call::LetGoRefused { .. } => {}
            Call::SleepUntil { reply, at } => {
                self.devices[device].sleeping.push((at, reply));
                self.devices[device].wake = self.devices[device]
                    .sleeping
                    .iter()
                    .map(|(at, _)| *at)
                    .min();
            }
            Call::Send { to, bytes, .. } => {
                // As the server: what the sender may not send reaches no one.
                if !matches!(to, Recipients::One(Endpoint::Editor(_) | Endpoint::Host)) {
                    self.sent.push((device, bytes.clone()));
                }
                match to {
                    Recipients::One(Endpoint::Editor(editor)) => {
                        let message = ToEditor::decode(&bytes).expect("an editor message");
                        if matches!(message, ToEditor::Snapshot(_)) {
                            self.devices[device].shown_at = self.steps;
                        }
                        self.received
                            .entry((device, editor))
                            .or_default()
                            .push(message.clone());
                        if let Some(unheard) = self.unheard.get_mut(&(device, editor)) {
                            unheard.push(message);
                            return;
                        }
                        let Some(mirror) = self.editors.get_mut(&(device, editor)) else {
                            return;
                        };
                        if let Some(answer) = mirror.receive(message) {
                            self.send_from_editor(device, editor, answer);
                        }
                    }
                    Recipients::One(Endpoint::Peer(peer)) => {
                        if let Some(to) = self.device_of(peer) {
                            self.relay_as(to, client, bytes);
                        }
                    }
                    Recipients::One(Endpoint::Host) => {}
                    Recipients::Peers => {
                        let participants = self.lease.clients();
                        for peer in participants {
                            if peer == client {
                                continue;
                            }
                            if let Some(to) = self.device_of(peer) {
                                self.relay_as(to, client, bytes.clone());
                            }
                        }
                    }
                }
            }
            Call::Publish {
                reply,
                expected,
                merging,
                content,
                journal: start,
                counts,
                ..
            } if !self.stalled => {
                let (run, base_parts) = (start.run, start.parts);
                let journal = JournalBase {
                    commit: start.commit,
                    sequence: start.sequence,
                    state: start.state,
                    parts: Vec::new(),
                };
                if journal.state.len() > self.largest_base_state {
                    self.failed_publishes += 1;
                    return self.to(device, |host| {
                        reply.send(host, &Err("a journal's base is too large".to_owned()))
                    });
                }
                if self.fail_publishes > 0 {
                    self.fail_publishes -= 1;
                    self.failed_publishes += 1;
                    return self.to(device, |host| {
                        reply.send(host, &Err("the connection is gone".to_owned()))
                    });
                }
                // As the server, which takes no seal from before a barrier its order holds, of an
                // earlier run, or short of what the order held as its run began.
                let kept_run = self.journal.as_ref().map_or(0, |kept| kept.run.number);
                let behind = self.offline_order.is_none()
                    && !self.other_order(device, run)
                    && (journal.sequence < self.order.barrier
                        || run.number < kept_run
                        || (run.number == kept_run && journal.sequence < self.run_starts));
                if expected != self.head || behind {
                    self.rejections += 1;
                    let head = self.head;
                    return self.to(device, |host| {
                        let outcome = PublishOutcome::Rejected(head);
                        let saved = Vec::new();
                        reply.send(host, &Ok(Publication { outcome, saved }))
                    });
                }
                if self.refuse_publishes {
                    self.failed_publishes += 1;
                    return self.to(device, |host| {
                        let outcome = PublishOutcome::Refused;
                        let saved = Vec::new();
                        reply.send(host, &Ok(Publication { outcome, saved }))
                    });
                }
                self.largest_written = self.largest_written.max(content.bytes.len());
                let parts = be_lib_parts::written_parts(&content.bytes, &content.parts);
                let manifest = self.vault.write(SEALING, C::CONTENT_TYPE, parts).unwrap();
                // What the content was saved as, as the host reads it from the commit.
                let saved = self
                    .vault
                    .outline(&manifest)
                    .unwrap()
                    .and_then(|outline| {
                        be_lib_parts::written_parts(&content.bytes, &content.parts)
                            .saved_as(&outline)
                    })
                    .unwrap_or_default();
                // As the server takes a seal's base as it wins the head, and as the host trims
                // with no new commit when there is nothing to commit.
                let base = |commit| JournalBase {
                    commit: Some(commit),
                    ..journal.clone()
                };
                if let Some(head) = expected
                    && merging.is_none()
                    && self.commits[&head].manifest == manifest
                {
                    if self.lease.is_holder(client) {
                        self.base_parts = base_parts.clone();
                        self.trim(device, run, base(head), Some(head));
                    }
                    let kept = self.kept_publishes;
                    return self.to(device, |host| {
                        let outcome = match kept {
                            true => PublishOutcome::Kept(head),
                            false => PublishOutcome::Published(head),
                        };
                        reply.send(host, &Ok(Publication { outcome, saved }))
                    });
                }
                let parents = expected
                    .into_iter()
                    .chain(merging.map(|merging| merging.ours))
                    .collect();
                let head = self.commit(manifest, parents);
                if let Some(stored) = self.commits.get_mut(&head) {
                    stored.sealed_through = counts.then_some((journal.sequence, run));
                    stored.sealed_offline = self.offline_order.is_some();
                }
                self.head = Some(head);
                self.publishes += 1;
                // As the server, whose journal starts from no publish that counts another order.
                if !self.other_order(device, run) {
                    if !self.lose_rebases {
                        self.base_parts = base_parts;
                    }
                    self.trim(device, run, base(head), expected);
                }
                let kept = self.kept_publishes;
                self.to(device, |host| {
                    let outcome = match kept {
                        true => PublishOutcome::Kept(head),
                        false => PublishOutcome::Published(head),
                    };
                    reply.send(host, &Ok(Publication { outcome, saved }))
                });
                if !self.quiet {
                    self.moved(head, Some(device));
                }
            }
            call @ Call::Publish { .. } => self.held.push((device, call)),
            call @ Call::Stash { .. } if self.stash_stalled => self.held.push((device, call)),
            Call::Stash {
                reply,
                parent,
                content,
                sealed_through,
                run,
                ..
            } => {
                let parts = be_lib_parts::written_parts(&content.bytes, &content.parts);
                let manifest = self.vault.write(SEALING, C::CONTENT_TYPE, parts).unwrap();
                let commit = self.commit(manifest, parent.into_iter().collect());
                let offline = sealed_through.is_some_and(|through| through > self.reach());
                if let Some(stored) = self.commits.get_mut(&commit) {
                    stored.sealed_through = sealed_through.map(|through| (through, run));
                    stored.sealed_offline = offline;
                }
                self.to(device, |host| reply.send(host, &Ok(commit)));
            }
            call @ Call::Load { .. } if self.load_stalled => self.held.push((device, call)),
            Call::Load {
                reply,
                commit,
                first_part,
            } if self.not_yet_loads > 0 || self.not_yet_commit == Some(commit) => {
                self.not_yet_loads = self.not_yet_loads.saturating_sub(1);
                let _ = first_part;
                let result: Result<be_sdk_type_api::Loaded, _> = Err(
                    be_sdk_type_api::LoadError::NotYet("not to be had yet".to_owned()),
                );
                self.to(device, |host| reply.send(host, &result));
            }
            Call::Load {
                reply,
                commit,
                first_part,
            } => {
                let result = match self.commits.get(&commit) {
                    Some(stored) => {
                        let loaded = match first_part {
                            true => self.vault.load_first(&stored.manifest),
                            false => self.vault.load(&stored.manifest),
                        };
                        loaded.map(be_sdk_type_api::Loaded::of).map_err(|error| {
                            be_sdk_type_api::LoadError::Unreadable {
                                why: error.to_string(),
                                misread: be_block_content::Misread::Damaged,
                            }
                        })
                    }
                    None => Err(be_sdk_type_api::LoadError::Unhad(
                        "no such commit".to_owned(),
                    )),
                };
                self.to(device, |host| reply.send(host, &result));
            }
            call @ Call::ReadPart { .. } if self.read_stalled => self.held.push((device, call)),
            Call::ReadPart { reply, part, range } => {
                self.part_reads += 1;
                if self.fail_reads > 0 {
                    self.fail_reads -= 1;
                    let result: Result<Vec<u8>, String> = Err("the server is unreachable".into());
                    return self.to(device, |host| reply.send(host, &result));
                }
                let result = self
                    .vault
                    .read_part(part, range.offset, range.length)
                    .map_err(|error| error.to_string());
                self.to(device, |host| reply.send(host, &result));
            }
            call @ Call::Append { .. } if self.stalled_appends => self.held.push((device, call)),
            Call::Append { reply, bytes, .. } => {
                let seq = self.log.len() as u64;
                let item = be_block_content::LogItem {
                    seq,
                    id: Uuid::from_u64_pair(client, seq),
                    author: Uuid::from_u64_pair(0, client),
                    arrival: self.now as i64,
                    payload: Some(bytes),
                    signer: be_block_content::Signer::Verified,
                    imported: None,
                };
                let place = be_sdk_type_api::host::LogPlace {
                    seq,
                    arrival: item.arrival,
                };
                let id = item.id;
                self.to(device, |host| {
                    reply.send(
                        host,
                        &Ok::<_, be_sdk_type_api::host::NotAppended>(
                            be_sdk_type_api::host::Appended {
                                id,
                                place: Some(place),
                            },
                        ),
                    )
                });
                self.log_item(item);
            }
            Call::KeepCarried {
                epoch,
                positions,
                carried,
                ..
            } => {
                let held = &mut self.devices[device];
                if epoch == held.status.epoch {
                    held.made_on = positions;
                    held.carried = carried;
                    held.told_carried += 1;
                }
            }
            Call::ReadLog { reply, from, limit } => {
                let page = be_block_content::LogPage {
                    size: Some(self.log.len() as u64),
                    items: self
                        .log
                        .iter()
                        .skip(
                            from.map_or(self.log.len().saturating_sub(limit as usize), |from| {
                                from as usize
                            }),
                        )
                        .take(limit as usize)
                        .cloned()
                        .collect(),
                    kept: Vec::new(),
                    refused: Vec::new(),
                };
                self.to(device, |host| reply.send(host, &Ok(page)));
            }
            Call::PartWriterNew { resource } => {
                self.writers.insert((device, resource.op()), Vec::new());
            }
            Call::PartWriterWrite { this, reply, bytes } => {
                if let Some(written) = self.writers.get_mut(&(device, this.op())) {
                    written.extend(bytes);
                }
                self.to(device, |host| reply.send(host, &()));
            }
            call @ Call::PartWriterFinish { .. } if self.stalled => self.held.push((device, call)),
            Call::PartWriterFinish { this, reply } => {
                let bytes = self
                    .writers
                    .get_mut(&(device, this.op()))
                    .map(std::mem::take)
                    .unwrap_or_default();
                self.parts_put += 1;
                if self.fail_puts > 0 {
                    self.fail_puts -= 1;
                    let result: Result<be_block_content::PartRef, String> =
                        Err("the server is unreachable".to_owned());
                    return self.to(device, |host| reply.send(host, &result));
                }
                let result = self
                    .vault
                    .write(
                        SEALING,
                        Uuid::nil(),
                        be_block_content::Part::from(bytes.as_slice()),
                    )
                    .map_err(|error| error.to_string())
                    .and_then(|manifest| manifest.root.ok_or_else(|| "no bytes".to_owned()));
                self.to(device, |host| reply.send(host, &result));
            }
            Call::ResumeSession {
                reply,
                local,
                on,
                sealed,
                run,
                remote: named,
                ..
            } => {
                self.resumed[device] += 1;
                if self.fail_resumes > 0 {
                    self.fail_resumes -= 1;
                    let result: Result<Resume, String> =
                        Err("the server is unreachable".to_owned());
                    return self.to(device, |host| reply.send(host, &result));
                }
                if self.moved_resumes > 0 {
                    self.moved_resumes -= 1;
                    return self.to(device, |host| reply.send(host, &Ok(Resume::Moved)));
                }
                let remote = named.or(self.head);
                let counted = named.is_none().then_some((sealed, run.number));
                self.resumes += 1;
                let resume = match self.resume(local, on, remote, counted) {
                    Resume::Merge { theirs, .. } if self.uncombined => {
                        Resume::Uncombined { theirs }
                    }
                    resume => resume,
                };
                self.end_unnoted = false;
                match self.stalled_resumes {
                    true => self.held_resumes.push((device, reply, resume)),
                    false => self.to(device, |host| reply.send(host, &Ok(resume))),
                }
            }
            Call::Claim { .. } => {
                if !self.devices[device].may_edit {
                    return;
                }
                self.lease
                    .write(self.order.sequence, client, MembershipChange::Claimed);
                self.lease_changed(None);
            }
            call @ Call::Submit { .. }
                if self.stalled_submits || self.stalled_from == Some(device) =>
            {
                self.held.push((device, call))
            }
            Call::Submit {
                reply, submission, ..
            } => {
                // As the server: a build the session does not speak is refused.
                if !self.lease.speaks(client) {
                    let refused = be_sdk_type_api::host::Submitted::NotTaken("refused".into());
                    return self.to(device, |host| reply.send(host, &refused));
                }
                if submission.payload.len() > self.largest_submission {
                    let refused = be_sdk_type_api::host::Submitted::NotTaken("too large".into());
                    return self.to(device, |host| reply.send(host, &refused));
                }
                if self.offline_submits {
                    let order = self.order;
                    let op = self.offline_order.get_or_insert(order).number(
                        be_block_session::Submission {
                            id: be_block_session::OpId {
                                origin: submission.origin,
                                counter: submission.counter,
                            },
                            base: submission.base,
                            barrier: submission.barrier,
                            payload: submission.payload,
                        },
                        None,
                    );
                    let entry = be_block_protocol::JournalEntry {
                        sequence: op.sequence,
                        origin: op.id.origin,
                        counter: op.id.counter,
                        base: op.base,
                        floor: op.floor,
                        received: op.received,
                        payload: op.payload,
                    };
                    self.with_replica(device, |replica, host| replica.sequenced(host, vec![entry]));
                    return self.to(device, |host| {
                        reply.send(host, &be_sdk_type_api::host::Submitted::Kept)
                    });
                }
                self.number(device, submission);
                self.to(device, |host| {
                    reply.send(host, &be_sdk_type_api::host::Submitted::Held)
                });
            }
            Call::RebaseJournal { journal, .. } => {
                let base = JournalBase {
                    commit: journal.commit,
                    sequence: journal.sequence,
                    state: journal.state,
                    parts: Vec::new(),
                };
                // As the server: a trim with no new commit is the holder's, on the head.
                if self.lease.is_holder(client) && base.commit == self.head && !self.refuse_trims {
                    self.base_parts = journal.parts;
                    let head = base.commit;
                    self.trim(device, journal.run, base, head);
                }
            }
            Call::Rejoin { .. } => {
                self.rejoins.push_back(device);
            }
            Call::ReportStatus { status, .. } => {
                if let Some(undo) = &status.undo {
                    self.devices[device].history = (undo.can_undo, undo.can_redo);
                    self.devices[device].undo = *undo;
                }
                self.devices[device].status = status;
            }
            Call::Described { description, .. } => {
                self.devices[device].described = Some(description);
                self.devices[device].described_at = self.steps;
            }
            Call::Conflict {
                ours,
                theirs,
                count,
                ..
            } => {
                self.conflicts.push((device, ours, theirs, count as usize));
            }
            Call::Error { message, .. } => {
                self.errors.push((device, message));
            }
        }
    }

    /// Takes `item` into the block's log, as the server would, and tells every open device's
    /// replica.
    fn log_item(&mut self, item: be_block_content::LogItem) {
        self.log.push(item.clone());
        for device in self.open_devices() {
            self.with_replica(device, |replica, host| {
                replica.logged(host, Some(item.seq + 1), vec![item.clone()])
            });
        }
    }

    /// As the server: numbers `submission` from `device` (unless the journal holds its id),
    /// keeps it in the journal and hands it to every participant, `device` too.
    fn number(&mut self, device: usize, submission: be_sdk_type_api::Submission) {
        self.largest_relay = self.largest_relay.max(submission.payload.len());
        let held = self.journal.as_ref().is_some_and(|journal| {
            journal.entries.iter().any(|entry| {
                entry.origin == submission.origin && entry.counter == submission.counter
            })
        });
        if held {
            return;
        }
        let op = self.order.number(
            be_block_session::Submission {
                id: be_block_session::OpId {
                    origin: submission.origin,
                    counter: submission.counter,
                },
                base: submission.base,
                barrier: submission.barrier,
                payload: submission.payload,
            },
            Some(self.now as i64),
        );
        let entry = be_block_protocol::JournalEntry {
            sequence: op.sequence,
            origin: op.id.origin,
            counter: op.id.counter,
            base: op.base,
            floor: op.floor,
            received: op.received,
            payload: op.payload,
        };
        self.numbered += 1;
        self.journal_tag = self.devices[device].tag;
        // A journal starts on the block's head as the server has it.
        let head = self.head;
        let tag = Hash::from_bytes(self.devices[device].tag.0);
        self.journal
            .get_or_insert_with(|| Journal {
                tag,
                run: FIRST,
                base: JournalBase {
                    commit: head,
                    sequence: 0,
                    state: Vec::new(),
                    parts: Vec::new(),
                },
                entries: Vec::new(),
                lost: false,
            })
            .entries
            .push(entry.clone());
        for peer in self.lease.clients() {
            if let Some(to) = self.device_of(peer)
                && !self.deaf.contains(&to)
            {
                let entry = entry.clone();
                self.with_replica(to, |replica, host| replica.sequenced(host, vec![entry]));
            }
        }
    }

    /// Numbers `payload` as a submission of `device`'s client that its replica never made, as
    /// a forger's or another build's would be, based on the order as it stands.
    fn submit_as(&mut self, device: usize, payload: Vec<u8>) {
        let submission = be_sdk_type_api::Submission {
            origin: u64::MAX - device as u64,
            counter: self.numbered as u64 + 1,
            base: self.order.sequence,
            barrier: false,
            payload,
        };
        self.number(device, submission);
        self.settle();
    }

    /// The operations the journal holds past its base, decoded.
    fn journal_operations(&self) -> Vec<C::Op> {
        let Some(journal) = &self.journal else {
            return Vec::new();
        };
        journal
            .entries
            .iter()
            .filter(|entry| entry.sequence > journal.base.sequence)
            .filter_map(|entry| match Submitted::decode(&entry.payload)?.entry {
                Entry::Operation(be_block_session::Payload::Inline(bytes)) => {
                    C::decode_operation(&bytes).ok()
                }
                _ => None,
            })
            .collect()
    }

    fn unstall(&mut self) {
        self.stalled = false;
        self.stash_stalled = false;
        self.read_stalled = false;
        self.load_stalled = false;
        self.stalled_submits = false;
        self.stalled_from = None;
        self.stalled_appends = false;
        self.stalled_resumes = false;
        for (device, reply, resume) in std::mem::take(&mut self.held_resumes) {
            self.to(device, |host| reply.send(host, &Ok(resume)));
        }
        for (device, call) in std::mem::take(&mut self.held) {
            self.act(device, call);
        }
        self.settle();
    }

    /// Hands `to` a message as relayed from `from`.
    fn relay_as(&mut self, to: usize, from: ClientId, bytes: Vec<u8>) {
        self.largest_relay = self.largest_relay.max(bytes.len());
        if self.deaf.contains(&to) {
            return;
        }
        let now = self.now;
        self.with_replica(to, |replica, host| {
            replica.message(host, Endpoint::Peer(from), bytes, now)
        });
    }
}

impl Sim<ProseContent> {
    /// The client `editor` on `device` makes what it inserts under: its own, as each editor's
    /// `LiveText` has (be-sdk-text's live_text.rs), never the replica's session client, so two
    /// editors of one block on one device never name what they insert alike. Unlike LiveText's,
    /// which are random, these are derived from the device and the editor, so tests repeat.
    fn editor_client(device: usize, editor: EditorId) -> u64 {
        1 << 63 | (device as u64) << 32 | editor
    }

    fn type_at(&mut self, device: usize, editor: EditorId, at: usize, typed: &str) {
        let client = Self::editor_client(device, editor);
        let op = self
            .mirror(device, editor)
            .text(ObjectId::ROOT, Prose::BODY)
            .and_then(|body| body.insert(client, at, typed.as_bytes().to_vec()))
            .expect("there is somewhere to type");
        self.operate(device, editor, Prose::BODY.edit(ObjectId::ROOT, op).into());
    }

    fn erase(&mut self, device: usize, editor: EditorId, range: std::ops::Range<usize>) {
        let op = self
            .mirror(device, editor)
            .text(ObjectId::ROOT, Prose::BODY)
            .and_then(|body| body.delete(range))
            .expect("there is something to erase");
        self.operate(device, editor, Prose::BODY.edit(ObjectId::ROOT, op).into());
    }

    fn typed(&self, device: usize, editor: EditorId) -> String {
        prose(self.mirror(device, editor))
    }
}

thread_local! {
    /// The part the merge below reads, and what it read.
    static PART: Cell<Option<be_block_content::PartRef>> = const { Cell::new(None) };
    static READ: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// A merge by parts that reads a saved part before it merges.
fn reading_merge(
    base: ChecklistContent,
    ours: ChecklistContent,
    theirs: ChecklistContent,
    parts: PartReader,
) -> Pin<Box<dyn Future<Output = Result<be_block_commit::MergeResult<ChecklistContent>, String>>>> {
    Box::pin(async move {
        let part = PART.with(Cell::get).ok_or("no part")?;
        let bytes = parts.read_all(part).await?;
        READ.with(|read| *read.borrow_mut() = bytes);
        Ok(ChecklistContent::merge3(&base, &ours, &theirs))
    })
}
fn merging_module() -> Module {
    let mut registration = Registration::of::<ChecklistContent>().undo::<ChecklistContent>();
    registration.replica_merge = Some(Rc::new(reading_merge as crate::replica::PartsMerge<_>));
    Module::new(vec![registration])
}
fn diverged() -> (Sim<ChecklistContent>, CommitId, CommitId) {
    let mut sim = Sim::<ChecklistContent>::new(1, merging_module);
    let mut base = ChecklistContent::default();
    let (first, created) = Checklist::add("first");
    base.apply(&created);
    let (second, created) = Checklist::add("second");
    base.apply(&created);
    let shared = sim.publish_elsewhere(&base);
    let edit = |item, text: &str| {
        let mut edited = base.clone();
        edited.apply(&Checklist::set_text(item, text));
        edited
    };
    let theirs = sim.publish_elsewhere(&edit(second, "second, revised"));
    let ours = sim.write(edit(first, "first, expanded").encode(), vec![shared]);
    let part = sim
        .vault
        .write(
            SEALING,
            Uuid::nil(),
            be_block_content::Part::from(&b"a closed segment"[..]),
        )
        .unwrap()
        .root
        .unwrap();
    PART.with(|held| held.set(Some(part)));
    (sim, ours, theirs)
}
/// A live pair of replicas whose owner has an unsealed edit, and the part their merge reads.
fn live() -> Sim<ChecklistContent> {
    let mut sim = Sim::<ChecklistContent>::new(2, merging_module);
    sim.open(0);
    sim.open(1);
    sim.attach(0, 1, true);
    sim.attach(1, 1, true);
    sim.operate(0, 1, add("unsealed"));
    sim.settle();
    let part = sim
        .vault
        .write(
            SEALING,
            Uuid::nil(),
            be_block_content::Part::from(&b"a closed segment"[..]),
        )
        .unwrap()
        .root
        .unwrap();
    PART.with(|held| held.set(Some(part)));
    sim
}
fn waiting_merge(
    _: ChecklistContent,
    _: ChecklistContent,
    _: ChecklistContent,
    _: PartReader,
) -> Pin<Box<dyn Future<Output = Result<be_block_commit::MergeResult<ChecklistContent>, String>>>> {
    Box::pin(std::future::pending())
}
fn waiting_module() -> Module {
    let mut registration = Registration::of::<ChecklistContent>().undo::<ChecklistContent>();
    registration.replica_merge = Some(Rc::new(waiting_merge as crate::replica::PartsMerge<_>));
    Module::new(vec![registration])
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Measured {
    width: f64,
    height: f64,
}

impl Root for Measured {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6d65_6173_7572_6564_2d66_6978_7475_0001);
}

type MeasuredContent = Document<Measured>;

fn measured_module() -> Module {
    Module::new(vec![Registration::of::<MeasuredContent>()])
}

/// The bytes of the one snapshot `device`'s `editor` was sent.
fn snapshot_sent(sim: &mut Sim<MeasuredContent>, device: usize, editor: EditorId) -> Vec<u8> {
    let sent = sim.take_received(device, editor);
    let snapshots = sent.into_iter().filter_map(|message| match message {
        ToEditor::Snapshot(snapshot) => Some(snapshot.bytes),
        _ => None,
    });
    let [snapshot] = <[Vec<u8>; 1]>::try_from(snapshots.collect::<Vec<_>>())
        .expect("an editor is sent one snapshot");
    snapshot
}

fn measured(width: f64, height: f64) -> Vec<u8> {
    MeasuredContent::new(&Measured { width, height }).encode()
}

/// Devices with a block at a head stored otherwise than this build writes it, open on the first:
/// what is stored, and `measured(1.5, 2.5)`, which is what it holds.
fn opened_on_a_form_of_its_own(devices: usize) -> (Sim<MeasuredContent>, Vec<u8>) {
    // The two fields in the other order, which reads the same and which this build writes in the
    // order of their ids.
    let (wide, tall) = (measured(1.5, 0.0), measured(0.0, 2.5));
    let head = [wide[0], 2 * wide[1]];
    let stored = [&head, &tall[2..], &wide[2..]].concat();
    let anew = MeasuredContent::decode(&stored)
        .expect("this build reads it")
        .encode();
    assert_eq!(anew, measured(1.5, 2.5));
    assert_ne!(stored, anew, "this build writes it otherwise");
    let mut sim = Sim::<MeasuredContent>::new(devices, measured_module);
    sim.head = Some(sim.write(stored.clone(), Vec::new()));
    sim.open(0);
    (sim, stored)
}
