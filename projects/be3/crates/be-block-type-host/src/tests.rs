use std::sync::Arc;

use be_block_client::refs::OpenEdits;
use be_block_client::{ClientError, Credentials, Peer, PeerConfig, RefsDb};
use be_block_commit::CommitId;
use be_block_content::{BlockContent, Misread};
use be_block_graph::BlockParent;
use be_block_protocol::ErrorCode;
use be_lib_parts::Manifest;
use be_sdk_type_api::{Change, Changed, Description, EditorId};
use be_sdk_type_testing::ledger::Ledger;
use be_sdk_type_testing::probe::{self, Probe};
use be_sdk_type_testing::sections::{self, Sections};
use be_sdk_type_testing::tally::{Tally, TallyOp};
use std::sync::Mutex;
use uuid::Uuid;

use crate::transfer::{Asked, Collected, For, NotCollected, Open, collect};
use crate::{Host, Replicas, in_process, started};
use be_block_client::BlockRead;
use be_block_content::block_url::block_url;
use be_block_store::ObjectStore;
use be_type_text::{TextBlock, TextContent};
use memory_store::MemoryStore;

mod a_block_closed_while_its_rejoin_is_held_and_opened_online_again_holds_its_journaled_edits;
mod a_block_closed_while_its_rejoin_is_held_lets_go_of_the_join_and_closes;
mod a_block_closing_as_the_connection_comes_back_closes;
mod a_block_known_without_a_head_whose_join_fails_is_not_shown_empty;
mod a_block_not_on_this_device_opened_offline_is_said_to_open_online;
mod a_block_opened_again_as_it_closes_opens_again;
mod a_block_opened_and_closed_again_as_it_rejoins_closes;
mod a_block_opened_without_access_opens_once_the_account_has_it;
mod a_block_out_of_reach_when_last_heard_of_loads_until_the_first_connect_ends;
mod a_block_read_once_an_editor_has_it_open_is_read_as_it_is;
mod a_block_reopened_while_its_rejoin_is_held_opens_again_holding_its_journaled_edits;
mod a_block_sent_while_its_replica_owes_a_seal_is_asked_for_it_once;
mod a_block_the_host_reads_sends_its_own_editor_no_snapshot;
mod a_block_whose_access_came_back_unheard_opens_at_once;
mod a_block_whose_access_comes_back_joins_again_without_reconnecting;
mod a_block_whose_creation_waits_joins_once_it_is_sent_not_on_reconnecting;
mod a_block_whose_kept_edits_stop_opening_as_its_replica_starts_opens_again_unlocked;
mod a_block_whose_last_edit_was_never_answered_joins_after_a_crash;
mod a_block_with_nothing_here_whose_join_times_out_is_opened_again;
mod a_build_of_other_formats_types_on_an_empty_journal_and_every_later_opening_holds_it;
mod a_build_of_the_same_formats_counts_what_the_servers_journal_holds_once;
mod a_build_of_the_same_formats_counts_what_was_edited_offline_before_it_once;
mod a_build_that_starts_the_order_over_loses_no_seal_that_waits_on_a_device_away;
mod a_closing_block_is_not_joined_again_and_closes;
mod a_closing_block_of_a_stopped_module_refuses_a_change;
mod a_copy_has_what_lies_where_this_version_does_not_read;
mod a_copy_leaves_out_what_lies_in_the_trash;
mod a_copy_made_while_blocks_move_in_it_links_to_none_of_the_original;
mod a_copy_that_comes_after_its_edit_was_merged_counts_in_no_later_merge;
mod a_detach_cut_off_anywhere_goes_on_and_has_each_file_once;
mod a_detached_account_has_every_file_and_version_here;
mod a_dropped_file_is_written_into_a_part_pinned_until_its_replica_goes;
mod a_file_the_server_lost_is_named_and_gone_on_without;
mod a_first_join_that_fails_while_connected_is_made_again;
mod a_followers_offline_edit_merges_against_the_holders_seal_the_server_pruned;
mod a_head_a_newer_version_saved_is_unreadable_and_not_reset;
mod a_head_gone_everywhere_opens_once_more_then_is_unreadable;
mod a_head_missing_before_any_join_answered_is_gone_only_once_one_did;
mod a_head_saved_as_a_damaged_one_opens_is_not_reset;
mod a_head_that_does_not_open_before_the_server_has_the_block_is_reset_once;
mod a_head_that_does_not_open_is_reset;
mod a_head_whose_root_does_not_open_is_reset;
mod a_head_written_on_a_seal_with_no_replica_open_is_merged_into_what_this_device_numbered;
mod a_head_written_with_no_replica_open_is_merged_into_what_this_device_numbered;
mod a_held_block_locked_as_it_loads_reads_once_its_key_comes_and_is_not_reset;
mod a_held_block_whose_join_finds_no_room_opens_and_joins_later;
mod a_held_rejoin_takes_its_own_next_entry_and_lets_go_once_sealed;
mod a_held_rejoin_takes_no_entry_another_order_numbered_next;
mod a_host_crash_with_a_held_drag_saves_nothing;
mod a_join_answered_after_its_replica_went_keeps_the_session_for_the_one_opening;
mod a_join_answered_after_this_device_numbered_offline_joins_once_its_seal_is_sent;
mod a_join_refused_while_the_block_seems_viewable_is_made_again;
mod a_journal_is_opened_on_the_commit_a_seal_was_made_on_only_when_it_reaches_the_seal;
mod a_journal_on_a_commit_gone_everywhere_opens_on_the_head;
mod a_journal_that_does_not_open_is_kept_and_opened_once_it_does;
mod a_key_searched_for_in_vain_is_searched_for_again_after_reconnecting;
mod a_known_block_the_server_says_is_not_there_is_joined_once;
mod a_large_paste_waiting_behind_an_edit_in_flight_over_a_restart_lands_after_a_crash;
mod a_load_a_loaded_replica_is_refused_leaves_it_open_as_it_is;
mod a_load_that_fails_for_good_waits_for_a_new_head_or_the_blocks_access_not_a_timer;
mod a_load_that_fails_for_now_is_made_again_not_called_unreadable;
mod a_made_up_session_whose_rejoin_failed_takes_only_its_own_order;
mod a_made_up_session_whose_rejoin_was_let_go_takes_only_its_own_order;
mod a_merge_goes_on_from_a_seal_the_server_let_go_of;
mod a_merge_of_a_made_up_session_heard_after_it_joined_leaves_the_servers_journal;
mod a_merge_over_parts_reads_only_the_parts_each_side_changed;
mod a_merge_replays_what_an_order_numbered_as_another_merge_landed;
mod a_merge_the_server_refuses_for_good_is_set_aside_with_what_it_merges;
mod a_merge_whose_answer_was_lost_in_a_crash_counts_each_edit_once;
mod a_module_restart_mid_drag_keeps_the_drag;
mod a_module_that_keeps_stopping_stops_for_good_and_says_so;
mod a_modules_answer_is_seen_after_the_host_task_spent_its_budget;
mod a_move_taken_back_is_answered_once_the_device_keeps_what_it_did;
mod a_new_block_edited_before_its_session_joins_is_undone_after;
mod a_new_text_typed_in_before_its_session_joins_is_undone_after;
mod a_part_a_merge_reuses_is_let_go_of_by_its_replicas_reach;
mod a_part_a_module_publishes_is_let_go_of_by_its_reach_and_kept_by_the_commit;
mod a_part_a_module_writes_in_pieces_is_held_and_read_back_whole;
mod a_part_read_for_an_editor_keeps_the_replicas_unsettled_until_answered;
mod a_part_writer_dropped_unfinished_ends_its_task_and_holds_nothing;
mod a_part_writer_open_when_its_module_restarts_ends_its_task_and_holds_nothing;
mod a_part_writer_written_too_far_ahead_of_sealing_is_let_go_of;
mod a_publish_heard_after_its_replica_rejoined_answers_the_earlier_opening;
mod a_refused_seal_is_asked_for_again_once_its_block_is_defined_anew_and_not_before;
mod a_rejected_seal_is_the_servers_once_it_takes_a_merge_that_holds_it;
mod a_rejoin_that_fails_while_connected_is_made_again;
mod a_rejoin_that_finds_its_block_locked_is_made_again_once_keys_arrive;
mod a_rejoin_whose_unsealed_edits_no_seal_can_take_waits_without_asking_again;
mod a_relay_refused_for_a_missing_key_waits_in_order_and_goes_with_its_replica;
mod a_relayed_message_sealed_with_a_key_another_search_awaits_waits_for_it;
mod a_reopened_replica_holds_an_editors_operations_less_those_replayed;
mod a_replacement_made_in_a_made_up_session_reaches_the_replica_on_joining;
mod a_replay_on_a_device_that_holds_none_of_its_parts_fetches_only_its_own_blocks;
mod a_replay_reads_only_parts_of_the_block_whose_journal_it_was_handed;
mod a_replica_asking_of_a_seal_beside_its_own_has_nothing_replayed;
mod a_replica_given_the_lease_is_clean_only_once_it_says_so_with_it;
mod a_replica_joining_its_session_trades_log_heads_with_the_participants;
mod a_replica_opened_again_after_a_restart_is_told_it_and_its_edit_lands_once;
mod a_replica_opened_again_takes_the_servers_journal_and_this_device_keeps_it;
mod a_replica_opens_again_when_a_seals_state_does_not_open;
mod a_replica_reaches_no_part_of_a_block_it_was_not_handed;
mod a_replica_that_cannot_combine_its_edits_says_so_and_leaves_them_to_another;
mod a_replica_that_ended_uncounts_only_the_operations_it_never_took;
mod a_replica_that_joins_on_an_older_head_is_behind_until_it_takes_the_newest;
mod a_replica_whose_offline_seal_is_set_aside_as_it_rejoins_opens_on_the_servers_head;
mod a_replica_whose_seal_is_taken_back_owes_another_until_it_sealed_again;
mod a_seal_of_an_earlier_offline_order_holds_nothing_of_the_next;
mod a_seal_of_what_the_server_numbered_past_here_leaves_this_devices_own_edits;
mod a_seal_on_a_base_this_device_numbered_counts_its_own_order;
mod a_seal_that_cannot_be_combined_is_set_aside_not_counted_twice;
mod a_seal_that_left_the_outbox_before_its_merge_was_taken_back_is_not_taken_for_sent;
mod a_stateless_request_reads_only_parts_of_the_commits_it_was_handed;
mod a_stream_of_relays_under_keys_that_cannot_be_got_costs_one_search_per_key;
mod a_submission_heard_after_its_replica_rejoined_lands_once;
mod a_text_edit_waiting_behind_one_in_flight_over_a_restart_lands_after_a_crash;
mod a_type_module_runs_in_rounds_with_the_same_trace_one_at_a_time_and_in_parallel;
mod a_version_is_held_wherever_its_writing_stops;
mod a_version_that_does_not_read_is_told_in_words_as_what_waits_meets_it;
mod a_version_the_server_lost_is_told_of_once_it_is_named_again;
mod a_workspace_deleted_after_an_attach_is_made_anew;
mod a_write_on_a_head_whose_root_does_not_open_fails;
mod an_account_attached_again_brings_what_is_new_where_it_lies;
mod an_account_with_nothing_yet_gets_my_files_as_they_lie;
mod an_attach_looks_for_a_free_place_only_so_often;
mod an_edit_and_a_definition_kept_beside_another_devices_head_both_reach_the_server;
mod an_edit_carried_over_a_restart_goes_again_as_it_was_carried_after_a_crash;
mod an_edit_carried_over_a_restart_offline_is_numbered_here;
mod an_edit_carried_over_a_restart_on_a_local_account_is_numbered_here;
mod an_edit_from_an_editor_that_left_before_its_block_joined_is_kept;
mod an_edit_kept_across_two_crashes_lands_once_with_one_typed_before_its_replica_loaded;
mod an_edit_made_as_the_rejoin_after_a_reconnect_is_answered_is_numbered_by_the_server;
mod an_edit_made_before_a_slow_join_is_answered_goes_on_from_this_devices_journal;
mod an_edit_made_before_a_slow_join_is_lost_goes_on_from_this_devices_journal;
mod an_edit_made_offline_after_joining_a_session_another_device_numbered_is_taken;
mod an_edit_made_offline_on_a_head_this_devices_journal_is_not_on_is_taken;
mod an_edit_made_on_the_content_from_before_a_replica_joins_lands_after;
mod an_edit_made_while_a_restarted_replica_rejoins_is_given_it_once;
mod an_edit_made_while_a_restarted_replica_rejoins_reaches_it_once_the_device_goes_offline;
mod an_edit_made_while_a_restarted_replica_rejoins_waits_on_through_a_second_restart;
mod an_edit_made_while_its_replica_reopens_is_shown_to_its_editor_once;
mod an_edit_never_answered_that_was_a_blocks_first_counts_once;
mod an_edit_numbered_after_a_joins_journal_was_read_lands_once;
mod an_edit_numbered_as_a_merge_landed_without_it_counts_once;
mod an_edit_numbered_between_a_seal_and_its_restart_counts_once;
mod an_edit_numbered_here_as_a_block_joins_survives_a_rejoin;
mod an_edit_numbered_offline_after_a_seal_survives_joining;
mod an_edit_numbered_offline_before_a_restart_survives_the_first_join_online;
mod an_edit_numbered_while_a_rejoin_is_answered_stays_in_this_devices_journal;
mod an_edit_of_a_block_opened_again_survives_a_crash_before_the_order_holds_it;
mod an_edit_of_my_files_that_only_this_device_has_keeps_it_attached;
mod an_edit_ordered_after_a_seal_is_given_once_to_a_restarted_replica;
mod an_edit_past_a_seal_that_was_never_sent_counts_once_as_its_block_joins_again;
mod an_edit_refused_before_it_was_sent_as_this_account_may_not_edit_is_numbered_here;
mod an_edit_sealed_beside_a_commit_waiting_in_the_outbox_is_merged_with_it;
mod an_edit_sealed_offline_counts_once_after_a_crash;
mod an_edit_sent_after_its_replica_made_a_clean_status_is_given_again_on_joining;
mod an_edit_that_failed_before_it_was_sent_goes_again_while_connected;
mod an_edit_that_failed_before_it_was_sent_is_numbered_offline;
mod an_edit_that_waits_long_for_a_key_is_told_of_once_until_it_comes;
mod an_edit_the_order_took_counts_once_though_what_was_saved_on_it_is_thinned;
mod an_edit_typed_after_a_crash_lost_two_the_order_holds_lands;
mod an_edit_typed_while_a_device_with_offline_edits_joins_reaches_the_server_once;
mod an_edit_whose_answer_a_lost_connection_took_after_a_seal_counts_once;
mod an_edit_whose_answer_never_came_counts_once_whoever_merges_it;
mod an_editor_attached_when_its_replica_reopens_is_sent_the_content_again;
mod an_editor_of_a_replica_that_cannot_open_again_is_told_it_failed_and_the_block_released;
mod an_editor_reads_no_part_of_another_block_its_replica_was_not_handed;
mod an_editor_reattached_across_joining_is_sent_a_snapshot_holding_what_was_given_again;
mod an_entry_a_rejoins_answer_holds_already_is_not_told_again;
mod an_entry_lost_among_those_parked_joins_afresh;
mod an_entry_numbered_while_a_rejoin_is_answered_is_there_after_a_restart;
mod an_entry_of_a_log_no_key_opened_is_followed_on_from_again;
mod an_entry_parked_as_the_device_goes_offline_is_not_in_its_order;
mod an_entry_parked_through_a_rejoin_is_in_this_devices_order_after_it;
mod an_entry_sealed_with_a_key_not_yet_here_reaches_the_replica_once_it_arrives;
mod an_export_of_a_block_whose_parents_lead_back_to_it_is_refused;
mod an_offline_merge_whose_journal_was_not_trimmed_in_a_crash_counts_each_edit_once;
mod another_accounts_file_stops_an_attach_and_a_shared_one_is_named;
mod attaching_an_account_brings_all_its_files_and_mixes_none;
mod each_edit_counts_once_in_the_runs_that_once_lost_or_doubled_one;
mod each_edit_counts_once_in_the_runs_where_one_went_unanswered;
mod each_edit_counts_once_where_a_device_crashes_before_it_wrote_what_it_sent;
mod each_edit_counts_once_where_two_seals_of_one_run_meet;
mod each_edit_counts_once_wherever_a_device_stops_in_a_merge;
mod each_edit_counts_once_wherever_a_network_or_a_process_stops;
mod edits_kept_again_after_the_device_let_go_of_them_open_whole_after_a_crash;
mod edits_never_answered_are_set_aside_where_no_base_can_be_told;
mod edits_never_answered_count_once_though_the_order_trimmed_them;
mod edits_set_aside_that_read_again_are_told_once;
mod edits_typed_offline_beside_a_commit_kept_here_reach_the_server_with_it;
mod edits_typed_offline_into_a_session_of_another_build_are_sealed_before_the_replica_diverges;
mod edits_typed_offline_whose_seal_before_joining_fails_reach_the_server;
mod files_go_beside_a_my_files_or_unfiled_that_is_anothers;
mod files_in_my_files_that_does_not_open_are_brought;
mod fleet;
mod loose_files_go_into_no_folder_that_was_moved_away;
mod loose_files_that_go_into_a_shared_workspace_are_told_as_seen_by_others;
mod memory_store;
mod news_of_a_block_whose_head_stayed_moves_no_replica;
mod only_the_types_own_app_writes_in_its_blocks_log;
mod search_text_of_a_type_that_loads_whole_is_narrowed_to_the_keys_asked_for;
mod search_text_reads_only_the_parts_asked_for_and_not_yet_indexed;
mod text_typed_before_its_join_is_answered_lands_where_it_was_typed;
mod two_hosts_in_one_process_each_send_a_type_to_their_own_module;
mod typing_seals_and_writes_each_kept_edit_once;
mod what_a_module_appends_reaches_the_server_signed_by_the_host_as_its_apps;
mod what_a_module_says_during_a_wait_on_it_is_taken_without_another_wake;
mod what_a_replica_opened_offline_replayed_from_its_journal_survives_a_restart_of_its_module;
mod what_a_replica_opened_offline_replayed_from_its_journal_survives_rejoining;
mod what_a_wait_on_a_module_handles_is_taken_as_a_change;
mod what_an_account_brings_is_known_for_the_accounts_own_everywhere;
mod what_an_attach_brings_is_there_once_wherever_it_stops;
mod what_an_attach_cannot_bring_is_named_and_stays;
mod what_an_attach_writes_is_there_once_wherever_it_stops;
mod what_an_edit_is_numbered_by_is_on_the_disk_before_it_goes;
mod what_another_account_hands_over_is_attached_where_it_lies_here;
mod what_goes_into_a_block_of_another_account_is_told;
mod what_is_new_in_a_folder_that_stays_waits_for_it;
mod what_my_files_take_after_an_attach_goes_to_the_same_workspace;
mod what_others_see_of_an_attach_is_told_though_the_account_owns_it;
mod what_two_devices_type_after_a_rejoin_that_took_an_edit_numbered_here_reaches_the_server_once;
mod what_was_deleted_there_comes_back_where_it_was_changed_here;
mod what_was_moved_on_one_side_lies_there_on_both_after_an_attach;

/// A host that keeps nothing but which editors it was given frames for, for tests of stateless
/// requests.
#[derive(Default)]
struct Quiet {
    to_editors: Vec<EditorId>,
    /// What each editor was sent, in order.
    frames: Vec<(EditorId, Vec<u8>)>,
    /// What was recorded as failing.
    errors: Vec<String>,
    /// What the person was told, in order.
    reported: Vec<String>,
    /// The blocks whose replicas were let go, in order.
    released: Vec<Uuid>,
    /// The heads the replicas said they are on, in order, each with whether it was behind.
    heads: Vec<(Option<CommitId>, bool)>,
    /// How many times the replicas were counted.
    counted: usize,
    /// The content each block was last said to hold.
    contents: std::collections::HashMap<Uuid, Vec<u8>>,
    /// The blocks found locked, until keys arrive.
    locked: std::collections::HashSet<Uuid>,
    /// The blocks whose edits the person was told wait for a key, until it comes.
    keyless: Vec<Uuid>,
    /// Whether it connects for the first time.
    connecting: bool,
}

impl<H: Host> Replicas<H> {
    /// Makes `change`, driving the replicas until its replica answers, and says whether it did.
    async fn change(
        &mut self,
        ctx: (&Arc<Peer<H::Store>>, &Arc<Mutex<H>>),
        block: Uuid,
        change: Change,
    ) -> bool {
        let Some(changed) = self.change_answered(block, change) else {
            return false;
        };
        let mut changed = std::pin::pin!(changed);
        loop {
            self.pump(ctx).await;
            if let Some(changed) = futures_util::FutureExt::now_or_never(changed.as_mut()) {
                return changed
                    .is_some_and(|changed| !matches!(changed, Changed::Not | Changed::Locked(_)));
            }
            self.woken().await;
        }
    }
}

impl Host for Quiet {
    type Store = MemoryStore;

    fn spawn(task: impl Future<Output = ()> + 'static) {
        tokio::task::spawn_local(task);
    }

    fn wake() {}

    /// A block nobody shared is this device's, which may write a blank over one that will not
    /// open.
    fn owned(_: &Arc<Mutex<Self>>, _: Uuid) -> bool {
        true
    }

    fn record(shared: &Arc<Mutex<Self>>, error: ClientError) {
        eprintln!("{error}");
        shared.lock().unwrap().errors.push(error.to_string());
    }

    fn record_sync(shared: &Arc<Mutex<Self>>, error: ClientError) {
        Self::record(shared, error);
    }

    fn not_taken(_: &Peer<Self::Store>, shared: &Arc<Mutex<Self>>, _: Uuid, code: ErrorCode) {
        Self::report(shared, format!("not taken: {code}"));
    }

    fn uncombined(
        _: &Peer<Self::Store>,
        shared: &Arc<Mutex<Self>>,
        _: Uuid,
        misread: Option<Misread>,
    ) {
        Self::report(shared, be_block_content::uncombined("a block", misread));
    }

    fn keys_late(_: &Peer<Self::Store>, shared: &Arc<Mutex<Self>>, blocks: &[Uuid]) {
        shared.lock().unwrap().keyless.extend(blocks);
    }

    fn key_came(shared: &Arc<Mutex<Self>>, block: Uuid) {
        shared.lock().unwrap().keyless.retain(|late| *late != block);
    }

    fn tell(
        _: &Peer<Self::Store>,
        shared: &Arc<Mutex<Self>>,
        _: Uuid,
        say: impl FnOnce(&str) -> String,
    ) {
        Self::report(shared, say("a block"));
    }

    fn report(shared: &Arc<Mutex<Self>>, message: String) {
        eprintln!("{message}");
        shared.lock().unwrap().reported.push(message);
    }

    fn connecting(shared: &Arc<Mutex<Self>>) -> bool {
        shared.lock().unwrap().connecting
    }

    fn set_locked(shared: &Arc<Mutex<Self>>, block: Uuid, locked: bool) {
        let mut held = shared.lock().unwrap();
        match locked {
            true => held.locked.insert(block),
            false => held.locked.remove(&block),
        };
    }

    fn status(shared: &Arc<Mutex<Self>>, _: Uuid, status: &crate::Status, behind: bool) {
        shared.lock().unwrap().heads.push((status.head, behind));
    }

    fn content(shared: &Arc<Mutex<Self>>, block: Uuid, _: Uuid, bytes: Vec<u8>) {
        shared.lock().unwrap().contents.insert(block, bytes);
    }

    fn to_editor(shared: &Arc<Mutex<Self>>, _: Uuid, editor: EditorId, frame: Vec<u8>) -> bool {
        let mut held = shared.lock().unwrap();
        held.to_editors.push(editor);
        held.frames.push((editor, frame));
        false
    }

    fn released(shared: &Arc<Mutex<Self>>, block: Uuid) {
        shared.lock().unwrap().released.push(block);
    }

    fn counted(
        shared: &Arc<Mutex<Self>>,
        _: Vec<crate::Owing>,
        _: Vec<crate::Owing>,
        _: Vec<crate::Owing>,
        _: impl FnOnce() -> usize,
    ) {
        shared.lock().unwrap().counted += 1;
    }
}

/// Runs `test` with a server, a peer signed in to it and a host holding the `Sections`,
/// `Probe` and text types.
fn with_test_types<F: Future<Output = ()>>(
    test: impl FnOnce(Arc<Peer<MemoryStore>>, Arc<Mutex<Quiet>>, Replicas<Quiet>) -> F,
) {
    with_test_types_on(be_block_client::Clock::real(), test);
}

/// As `with_test_types`, its modules on `clock`.
fn with_test_types_on<F: Future<Output = ()>>(
    clock: be_block_client::Clock,
    test: impl FnOnce(Arc<Peer<MemoryStore>>, Arc<Mutex<Quiet>>, Replicas<Quiet>) -> F,
) {
    with_devices(false, false, clock, |peer, _, _, shared, replicas| {
        test(peer, shared, replicas)
    });
}

/// As `with_test_types`, the peer reaching the server through a relay the test can hold
/// requests on (`Relay::hold_requests`): what a process that crashed sent reaches the server
/// late, as its connection lingers, after a process opened since sent the same.
fn with_relayed_test_types<F: Future<Output = ()>>(
    test: impl FnOnce(
        Arc<Peer<MemoryStore>>,
        Arc<be_block_fault_relay::Relay>,
        Arc<Mutex<Quiet>>,
        Replicas<Quiet>,
    ) -> F,
) {
    with_devices(
        false,
        true,
        be_block_client::Clock::real(),
        |peer, _, relay, shared, replicas| {
            test(
                peer,
                relay.expect("the peer reaches the server through a relay"),
                shared,
                replicas,
            )
        },
    );
}

/// As `with_test_types`, with another device of the same account, signed in on a store of its
/// own.
fn with_another_device<F: Future<Output = ()>>(
    test: impl FnOnce(
        Arc<Peer<MemoryStore>>,
        Peer<MemoryStore>,
        Arc<Mutex<Quiet>>,
        Replicas<Quiet>,
    ) -> F,
) {
    with_another_device_on(be_block_client::Clock::real(), test);
}

/// As `with_another_device`, this device's modules on `clock`.
fn with_another_device_on<F: Future<Output = ()>>(
    clock: be_block_client::Clock,
    test: impl FnOnce(
        Arc<Peer<MemoryStore>>,
        Peer<MemoryStore>,
        Arc<Mutex<Quiet>>,
        Replicas<Quiet>,
    ) -> F,
) {
    with_devices(true, false, clock, |peer, another, _, shared, replicas| {
        test(
            peer,
            another.expect("another device signed in"),
            shared,
            replicas,
        )
    });
}

fn with_devices<F: Future<Output = ()>>(
    another: bool,
    relayed: bool,
    clock: be_block_client::Clock,
    test: impl FnOnce(
        Arc<Peer<MemoryStore>>,
        Option<Peer<MemoryStore>>,
        Option<Arc<be_block_fault_relay::Relay>>,
        Arc<Mutex<Quiet>>,
        Replicas<Quiet>,
    ) -> F,
) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    tokio::task::LocalSet::new().block_on(&runtime, async {
        be_lib_build_id::install("test");
        let server = be_server::Running::start(be_server::ServerConfig::OPEN).await;
        SERVER_OBJECTS.set(Some(server.directory.join("objects")));
        let email = format!("{}@example.com", Uuid::new_v4().simple());
        let phrase = be_block_keys::RecoveryPhrase::generate();
        let token = server.register(&email, "Owner").await;
        let relay = relayed.then(|| Arc::new(be_block_fault_relay::Relay::start(server.address)));
        // The first device goes through the relay; another reaches the server itself.
        let url = be_block_client::socket_url(&server.url);
        let relayed_url = relay
            .as_ref()
            .map(|relay| be_block_client::socket_url(&relay.url()));
        let device = |organization: Option<Uuid>| {
            let url = match (organization, &relayed_url) {
                (None, Some(relayed)) => relayed.clone(),
                _ => url.clone(),
            };
            let config = PeerConfig::new(url, phrase.secret(), Credentials::Token(token.clone()))
                .organization(organization);
            let store = MemoryStore::new();
            // The first device's, which `lose_everywhere` and `on_the_disk` reach.
            let config = match organization {
                Some(_) => config,
                None => {
                    DEVICE_STORE.set(Some(store.clone()));
                    let file = server.directory.join("device.sqlite3");
                    let open = move || RefsDb::open(&file).expect("the device's refs open");
                    let config = config.refs(open());
                    let (url, secret) = (config.url.clone(), phrase.secret());
                    let credentials = Credentials::Token(token.clone());
                    DEVICE_STARTS.set(Some(Box::new(move || {
                        PeerConfig::new(url.clone(), secret.clone(), credentials.clone())
                            .refs(open())
                    })));
                    config
                }
            };
            async move {
                Peer::connect(config, store)
                    .await
                    .expect("the peer signs in")
            }
        };
        let peer = device(None).await;
        listen(&peer);
        let another = match another {
            true => Some(device(Some(peer.organization())).await),
            false => None,
        };
        let modules = test_modules(clock).await;
        test(
            Arc::new(peer),
            another,
            relay,
            Arc::new(Mutex::new(Quiet::default())),
            Replicas::new(modules),
        )
        .await;
        server.stop().await;
    });
}

thread_local! {
    /// Where the test's server keeps its objects, and the first device's store.
    static SERVER_OBJECTS: std::cell::Cell<Option<std::path::PathBuf>> = const { std::cell::Cell::new(None) };
    static DEVICE_STORE: std::cell::Cell<Option<MemoryStore>> = const { std::cell::Cell::new(None) };
    /// What a process started now on the first device would open.
    static DEVICE_STARTS: std::cell::Cell<Option<Box<dyn Fn() -> PeerConfig>>> = const { std::cell::Cell::new(None) };
}

/// The local edits of `block` a process started now would find on the first device, `peer`.
fn on_the_disk(peer: &Peer<MemoryStore>, block: Uuid) -> Option<OpenEdits> {
    let starts = DEVICE_STARTS.take().expect("the test has a device");
    let config = starts().organization(Some(peer.organization()));
    DEVICE_STARTS.set(Some(starts));
    let started = Peer::cached(config, peer.account(), MemoryStore::new());
    let (kept, _) = started.expect("it kept its session").open_edits(block)?;
    Some(kept)
}

/// Loses the object `hash` everywhere, from the first device's store and the server's, as one
/// gone for good would be: the server still names the commits that hold it.
fn lose_everywhere(hash: be_lib_parts::Hash) {
    use be_block_store::ObjectStore;
    let store = DEVICE_STORE.take().expect("a device signed in");
    store.remove(hash).expect("the device lets the object go");
    DEVICE_STORE.set(Some(store));
    let objects = SERVER_OBJECTS.take().expect("the server started");
    be_block_store::FileStore::open(&objects)
        .expect("the server's objects open")
        .remove(hash)
        .expect("the server lets the object go");
    SERVER_OBJECTS.set(Some(objects));
}

thread_local! {
    /// What the connection the test listens to says: the order's entries and leases, which the
    /// worker's loop hands the replicas in be-host-stack.
    static EVENTS: std::cell::RefCell<Option<(
        Arc<be_block_client::Connection>,
        tokio::sync::broadcast::Receiver<be_block_client::Event>,
    )>> = const { std::cell::RefCell::new(None) };
}

/// Listens to `peer`'s connection, a new one after it reconnects.
fn listen(peer: &Peer<MemoryStore>) {
    let connection = peer.connection();
    EVENTS.with(|events| {
        let mut events = events.borrow_mut();
        if events
            .as_ref()
            .is_none_or(|(listened, _)| !Arc::ptr_eq(listened, &connection))
        {
            let receiver = connection.subscribe();
            *events = Some((connection, receiver));
        }
    });
}

/// Hands the replicas what the connection said since this was last asked.
fn hear(peer: &Arc<Peer<MemoryStore>>, shared: &Arc<Mutex<Quiet>>, replicas: &mut Replicas<Quiet>) {
    listen(peer);
    let heard: Vec<be_block_client::Event> = EVENTS.with(|events| {
        let mut events = events.borrow_mut();
        let Some((_, receiver)) = events.as_mut() else {
            return Vec::new();
        };
        std::iter::from_fn(|| receiver.try_recv().ok()).collect()
    });
    for event in heard {
        replicas.heard((peer, shared), &event);
    }
}

/// Waits for a module or the connection to say something, and hands the replicas all of it.
async fn step(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) {
    hear(peer, shared, replicas);
    let listened = EVENTS.with(|events| events.borrow_mut().take());
    // A module's timer (a seal due once its edits go quiet) is fired as the worker's loop would.
    let wake_at = replicas.modules.wake_at();
    let clock = replicas.modules.clock().clone();
    let timer = async move {
        match wake_at {
            Some(at) => clock.sleep_until(at).await,
            None => std::future::pending().await,
        }
    };
    let listened = match listened {
        Some((connection, mut receiver)) => {
            let heard = tokio::select! {
                () = replicas.woken() => None,
                () = timer => None,
                heard = receiver.recv() => heard.ok(),
            };
            EVENTS.with(|events| *events.borrow_mut() = Some((connection, receiver)));
            heard
        }
        None => {
            tokio::select! {
                () = replicas.woken() => {}
                () = timer => {}
            }
            None
        }
    };
    replicas.modules.tick_due();
    if let Some(event) = listened {
        replicas.heard((peer, shared), &event);
    }
    hear(peer, shared, replicas);
    replicas.pump((peer, shared)).await;
}

/// Gives `mirror` what the replica sent `editor` of `block` since its frames were last taken,
/// as the editor would take it, and relays what it answers. Frames for other editors stay for
/// them.
fn receive_frames<C: be_block_content::LiveEdit + Clone + Default>(
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    editor: EditorId,
    mirror: &mut be_sdk_type_guest::editor::EditorMirror<C>,
) {
    let frames: Vec<Vec<u8>> = {
        let mut held = shared.lock().unwrap();
        let (mine, others) = std::mem::take(&mut held.frames)
            .into_iter()
            .partition(|(to, _)| *to == editor);
        held.frames = others;
        mine.into_iter().map(|(_, frame)| frame).collect()
    };
    for frame in frames {
        let message = be_sdk_type_guest::editor::ToEditor::decode(&frame);
        // What the mirror answers goes back to the replica, as an editor sends it.
        if let Some(answer) = message.and_then(|message| mirror.receive(message)) {
            replicas.relay_from_editor(block, editor, answer.encode(), std::time::Instant::now());
        }
    }
}

/// Attaches `editor` to the open `block` and waits until it is shown its content.
async fn attach_mirror<C: be_block_content::LiveEdit + Clone + Default>(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    editor: EditorId,
) -> be_sdk_type_guest::editor::EditorMirror<C> {
    let mut mirror = be_sdk_type_guest::editor::EditorMirror::<C>::default();
    replicas.attach(block, editor, true);
    replicas.relay_from_editor(
        block,
        editor,
        be_sdk_type_guest::editor::FromEditor::Resend.encode(),
        std::time::Instant::now(),
    );
    replicas.pump((peer, shared)).await;
    receive_frames(shared, replicas, block, editor, &mut mirror);
    while mirror.content().is_none() {
        replicas.woken().await;
        replicas.pump((peer, shared)).await;
        receive_frames(shared, replicas, block, editor, &mut mirror);
    }
    mirror
}

/// Types `text` at the start of what `mirror` shows, as its editor, numbered by the session
/// state it was shown, as an editor's edits are.
fn type_at_start(
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    editor: EditorId,
    mirror: &mut be_sdk_type_guest::editor::EditorMirror<be_type_text::TextContent>,
    text: &str,
) {
    let shown = mirror.content().expect("the editor was shown the text");
    let typed = be_type_text::TextBlock::insert(shown, 3, 0, text.as_bytes())
        .expect("there is somewhere to type");
    let message = mirror.operate(None, typed).expect("the editor has content");
    replicas.relay_from_editor(block, editor, message.encode(), std::time::Instant::now());
}

/// A module serving the counter type that, told to (`tell`), makes a part writer under a
/// replica, writes to it without waiting and holds it, then drops it unfinished: for tests of
/// how the host ends a writer's task.
struct Writing {
    serving: be_sdk_type_guest::Serving,
    writer: Option<be_sdk_type_api::host::guest::PartWriter>,
}

/// What `write_under` has a `Writing` module write.
const WRITTEN: [u8; 1000] = [7; 1000];

enum Writer {
    /// Make one under the replica of this op and write writes of these many bytes to it, each
    /// answer kept in `WROTE`.
    Open(be_sdk_type_api::ops::OpId, Vec<usize>),
    /// Drop it, then finish a writer made under the replica of this op with nothing written,
    /// keeping what that answered in `UNWRITTEN`: as the host takes calls in order, its answer
    /// comes after the host heard the drop.
    Drop(be_sdk_type_api::ops::OpId),
}

thread_local! {
    static TOLD: std::cell::RefCell<Option<Writer>> = const { std::cell::RefCell::new(None) };
    static WAKER: std::cell::RefCell<Option<be_sdk_type_guest::abi::Waker>> =
        const { std::cell::RefCell::new(None) };
    static UNWRITTEN: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    static WROTE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl be_sdk_type_guest::abi::Guest for Writing {
    fn start(waker: be_sdk_type_guest::abi::Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        WAKER.set(Some(waker));
        Ok(Self {
            serving: be_sdk_type_guest::Serving::new(be_type_example_counter::block_types()),
            writer: None,
        })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<be_sdk_type_guest::abi::Flow, String> {
        use be_sdk_type_api::host::guest::PartWriter;
        use be_sdk_type_api::ops::guest as ops;
        self.serving.step(inbound, outbound);
        let Some(told) = TOLD.take() else {
            return Ok(be_sdk_type_guest::abi::Flow::Running);
        };
        let writer = &mut self.writer;
        self.serving.enter(|| match told {
            Writer::Open(replica, writes) => {
                let made = ops::with_parent(replica, PartWriter::new);
                for length in writes {
                    let wrote = made.write(vec![7; length]);
                    ops::spawn(async move {
                        let answer = wrote.await;
                        WROTE.with_borrow_mut(|wrote| wrote.push(format!("{answer:?}")));
                    });
                }
                *writer = Some(made);
            }
            Writer::Drop(replica) => {
                drop(writer.take());
                let empty = ops::with_parent(replica, PartWriter::new);
                let finished = empty.finish();
                ops::spawn(async move {
                    let answer = finished.await;
                    drop(empty);
                    UNWRITTEN.set(Some(format!("{answer:?}")));
                });
            }
        });
        self.serving.step(Vec::new(), outbound);
        Ok(be_sdk_type_guest::abi::Flow::Running)
    }
}

/// Replicas whose only module is a `Writing` one.
async fn writing_replicas() -> Replicas<Quiet> {
    Replicas::new(
        started(
            vec![in_process::<Writing>("test.writing")],
            be_block_client::Clock::real(),
        )
        .await,
    )
}

/// Tells the `Writing` module to make a writer under the replica of `block` and waits until
/// the host serves it.
async fn write_under(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    let replica = replicas.replica_op(block).expect("the block is open");
    tell(Writer::Open(replica, vec![WRITTEN.len()]));
    while replicas.writing() == 0 {
        step(peer, shared, replicas).await;
    }
}

/// Tells the `Writing` module `told` and wakes it.
fn tell(told: Writer) {
    TOLD.set(Some(told));
    WAKER.with_borrow(|waker| waker.as_ref().expect("the module started").wake());
}

/// Asserts that the part `WRITTEN` makes under `block`'s key was never held for it, so another
/// device cannot read it.
async fn assert_unheld(peer: &Peer<MemoryStore>, another: &Peer<MemoryStore>, block: Uuid) {
    let mut writer = peer.part_writer(block).await.expect("a writer");
    writer.write(&WRITTEN).expect("written");
    let part = writer
        .finish()
        .expect("sealed")
        .part()
        .expect("a byte was written");
    assert!(
        another.read_part(part, 0, part.length()).await.is_err(),
        "the writer's part was never held for the block"
    );
}

/// `bytes` written as one part of `block` (`Peer::part_writer`) and held for it
/// (`Peer::hold_part`), as a type module's `part-writer` puts a part.
async fn put_part<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    bytes: &[u8],
) -> Result<be_lib_parts::PartRef, ClientError> {
    let mut writer = peer.part_writer(block).await?;
    writer.write(bytes)?;
    let written = writer.finish()?;
    let part = written
        .part()
        .ok_or_else(|| ClientError::Encoding("a part needs at least one byte".to_owned()))?;
    peer.hold_part(block, part).await?;
    Ok(part)
}

/// The counter's type module as wasm (`COUNTER_IN_WASM`).
const COUNTER_TYPES: &[u8] = include_bytes!(env!("COUNTER_TYPES_WASM"));

thread_local! {
    /// Whether `test_modules` runs the counter's type module as wasm, on a thread of its own
    /// (`modules::wasm`), rather than in process.
    static COUNTER_IN_WASM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The modules of the test types and the text and counter types, on `clock`.
async fn test_modules(clock: be_block_client::Clock) -> crate::Modules {
    test_modules_of(clock, None).await
}

/// The test's modules, of a build whose formats are those `formats` names: this one does not read
/// the journals another writes.
async fn test_modules_of(
    clock: be_block_client::Clock,
    formats: Option<&'static str>,
) -> crate::Modules {
    let counter = match COUNTER_IN_WASM.get() {
        true => crate::modules::wasm("be3.counter", |host| host.load_bytes(COUNTER_TYPES)),
        false => in_process::<be_type_example_counter::BlockTypes>("be3.counter"),
    };
    let mut modules = started(
        vec![
            in_process::<sections::BlockTypes>("test.sections"),
            in_process::<probe::BlockTypes>("test.probe"),
            in_process::<be_sdk_type_testing::tally::BlockTypes>("test.tally"),
            in_process::<be_sdk_type_testing::ledger::BlockTypes>("test.ledger"),
            in_process::<be_type_text::BlockTypes>("be3.text"),
            counter,
        ],
        clock,
    )
    .await;
    if let Some(formats) = formats {
        modules.take_formats_for(formats);
    }
    modules
}

/// The ten sections, `changed` ones replaced, as a part of the block of their own: the
/// manifest a commit of it would hold.
async fn written(peer: &Peer<MemoryStore>, block: Uuid, changed: &[(usize, &str)]) -> Manifest {
    let mut content = base();
    for (index, text) in changed {
        content.set(*index, text);
    }
    peer.write_content(block, Sections::CONTENT_TYPE, content.parts())
        .await
        .expect("the content is written")
}

fn base() -> Sections {
    Sections::of(&[
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ])
}

/// Each section's part in a manifest, as the type loads it.
async fn section_parts(
    peer: &Peer<MemoryStore>,
    manifest: &Manifest,
) -> Vec<be_lib_parts::PartRef> {
    let stored = peer
        .load_first_part(manifest)
        .await
        .expect("the first part loads");
    let content = Sections::from_stored(&stored).expect("the sections decode");
    (0..sections::SECTIONS)
        .map(|index| content.saved(index).expect("every section is a part"))
        .collect()
}

/// Asks for the sections with `journal` replayed on none, as a reader outside the session does.
fn replaying(
    connection: &mut be_sdk_type_api::ops::Connection,
    journal: be_block_protocol::Journal,
) -> be_sdk_type_api::Ticket<Result<be_sdk_type_api::Written, be_sdk_type_api::Failure>> {
    let held = journal.base.sequence;
    be_sdk_type_api::replicas::embed::replay(
        connection,
        Sections::CONTENT_TYPE,
        None,
        journal,
        held,
        Vec::new(),
    )
}

/// A journal on `head`, by the build `tag` names, whose base state goes by `part`, with one
/// entry past it, so a reader outside the session replays it.
fn journal_by(
    tag: be_sdk_type_api::SessionTag,
    head: Option<be_block_commit::CommitId>,
    part: be_lib_parts::PartRef,
) -> be_block_protocol::Journal {
    let kept = be_sdk_type_guest::wire::Submitted {
        first: 1,
        through: 0,
        unanswered: None,
        entry: be_sdk_type_guest::wire::Entry::Keep {
            commit: be_block_commit::CommitId::from_hash(be_lib_parts::Hash::of(b"kept")),
            dropped_by: 0,
        },
    };
    be_block_protocol::Journal {
        tag: be_lib_parts::Hash::from_bytes(tag.0),
        run: be_block_commit::Run::first(Uuid::nil()),
        base: be_block_protocol::JournalBase {
            commit: head,
            sequence: 0,
            state: be_sdk_type_guest::wire::BaseState {
                part: Some(part),
                ..be_sdk_type_guest::wire::BaseState::default()
            }
            .encode(),
            parts: Vec::new(),
        },
        entries: vec![be_block_protocol::JournalEntry {
            sequence: 1,
            origin: 1,
            counter: 1,
            base: 0,
            floor: 0,
            received: None,
            payload: kept.encode(),
        }],
        lost: false,
    }
}

async fn block(peer: &Peer<MemoryStore>) -> Uuid {
    peer.create::<Sections>(BlockParent::Root)
        .await
        .expect("the block is made")
}

/// A block of `Sections` that references itself, and its head, once `spoil` did something to an
/// object of the head's content, given its root node and its first chunk, which a replica loads.
async fn spoiled_head(
    peer: &Peer<MemoryStore>,
    spoil: impl FnOnce(&MemoryStore, [be_lib_parts::Hash; 2]),
) -> (Uuid, CommitId) {
    let block = block(peer).await;
    let content = be_block_client::NewContent {
        references: vec![block],
        ..be_block_client::NewContent::of(&base())
    };
    let saved = peer
        .force_update(block, Sections::CONTENT_TYPE, &content)
        .await
        .expect("the block is written");
    let (be_block_client::Saved::Published(head) | be_block_client::Saved::Kept(head)) = saved
    else {
        panic!("it has a head: {saved:?}");
    };
    let loaded = peer.load_head(block, head).await.expect("the head loads");
    let objects = peer.objects_of(&loaded.manifest).await;
    let [root, chunk, ..] = objects.expect("its nodes read")[..] else {
        panic!("its content is a chunk or more under a node");
    };
    assert_eq!(root, loaded.manifest.root.expect("it has content").hash());
    let store = DEVICE_STORE.take().expect("a device signed in");
    spoil(&store, [root, chunk]);
    DEVICE_STORE.set(Some(store));
    (block, head)
}

/// Breaks the seal of `object`.
fn damage(store: &MemoryStore, object: be_lib_parts::Hash) {
    use be_block_store::ObjectStore;
    let mut sealed = store.get(object).expect("the store reads").expect("held");
    *sealed.last_mut().expect("it has bytes") ^= 1;
    store.answer(object, sealed);
}

/// Opens a block at a head `spoil` did something to (`spoiled_head`): the block, and why it is
/// unreadable, or `None` once a blank is written over it.
async fn opened_on_a_spoiled_head(
    (peer, shared): (&Arc<Peer<MemoryStore>>, &Arc<Mutex<Quiet>>),
    replicas: &mut Replicas<Quiet>,
    spoil: impl FnOnce(&MemoryStore, [be_lib_parts::Hash; 2]),
) -> (Uuid, Option<String>) {
    let (block, head) = spoiled_head(peer, spoil).await;
    replicas
        .open((peer, shared), block, Sections::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    loop {
        let unreadable = replicas.status(block).and_then(|status| status.unreadable);
        if peer.remote_head(block).await.expect("the server answers") != Some(head) {
            return (block, None);
        }
        if unreadable.is_some() {
            return (block, unreadable);
        }
        replicas.woken().await;
        replicas.pump((peer, shared)).await;
    }
}

/// A block of `Sections` at a published head, with a definition naming it "Renamed" kept in the
/// outbox on that head and an edit of section 2 sealed beside it, on that head too, and handed
/// to `publish_sealed`: the block, its head, the definition and the edit.
async fn sealed_beside_a_definition(
    peer: &Peer<MemoryStore>,
) -> (Uuid, CommitId, CommitId, CommitId) {
    let block = block(peer).await;
    let head = match peer.save(block, &base(), None).await {
        Ok(be_block_client::Saved::Published(head)) => head,
        saved => panic!("the base publishes: {saved:?}"),
    };
    peer.keep_definition(block, |metadata| {
        metadata.insert(&be_block_content::NAME, &"Renamed".to_owned());
    })
    .await
    .expect("the definition is kept here");
    let definition = peer.local_head(block).expect("the definition is sealed");
    assert_ne!(definition, head);
    let edited = written(peer, block, &[(2, "TWO")]).await;
    let edit = match peer
        .seal(block, be_block_client::Write::written(edited, Some(head)))
        .await
        .expect("the edit is sealed")
    {
        be_block_client::Sealed::Sealed(edit) => edit,
        sealed => panic!("the edit changes the block: {sealed:?}"),
    };
    assert_eq!(
        peer.publish_sealed(block, edit)
            .await
            .expect("the edit is kept"),
        be_block_client::Saved::Kept(edit),
        "the edit waits behind the definition sealed before it"
    );
    (block, head, definition, edit)
}

/// The name and the given sections of the server's head of `block`, as the server has it.
async fn on_the_server(
    peer: &Peer<MemoryStore>,
    block: Uuid,
    sections: &[usize],
) -> (Option<String>, Vec<Option<Vec<u8>>>) {
    let head = peer
        .remote_head(block)
        .await
        .expect("the head is read")
        .expect("the block has a head");
    let name = peer
        .metadata_of(block, head)
        .await
        .expect("the metadata is read")
        .get(&be_block_content::NAME);
    let manifest = peer
        .load_reached(head)
        .await
        .expect("the head is read")
        .manifest;
    let stored = peer
        .load_manifest(&manifest)
        .await
        .expect("the head's content is read");
    let content = Sections::from_stored(&stored).expect("the sections decode");
    let sections = sections
        .iter()
        .map(|index| content.section(*index).map(<[u8]>::to_vec))
        .collect();
    (name, sections)
}

// Of a `Tally` whose order restarts with an edit on its way.

/// Waits on the modules and what they answer, without hearing the connection: what the server
/// ordered meanwhile reaches the replicas only at the next `step`.
async fn pump_until(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    what: &str,
    done: impl Fn(&Replicas<Quiet>) -> bool,
) {
    let waited = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        replicas.pump((peer, shared)).await;
        while !done(replicas) {
            replicas.woken().await;
            replicas.pump((peer, shared)).await;
        }
    })
    .await;
    assert!(waited.is_ok(), "never {what}");
}

async fn step_until_replicas(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    what: &str,
    done: impl Fn(&Replicas<Quiet>, &Arc<Mutex<Quiet>>) -> bool,
) {
    let waited = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        while !done(replicas, shared) {
            step(peer, shared, replicas).await;
        }
    })
    .await;
    assert!(waited.is_ok(), "never {what}");
}

/// How many entries the server's order holds of `block`, as this device heard them.
fn heard_entries_of(peer: &Peer<MemoryStore>, block: Uuid) -> usize {
    peer.local_journal(block)
        .ok()
        .flatten()
        .map_or(0, |journal| journal.entries.len())
}

/// As `step_until_replicas`, hearing what the connection said before each look: `step` waits for
/// something more, which may never come once what `done` looks for was said.
async fn heard_until(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    what: &str,
    done: impl Fn(&Replicas<Quiet>) -> bool,
) {
    let waited = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            hear(peer, shared, replicas);
            if done(replicas) {
                return;
            }
            step(peer, shared, replicas).await;
        }
    })
    .await;
    assert!(waited.is_ok(), "never {what}");
}

/// Waits until the server numbered what `block`'s replica submitted: until it is answered. The
/// device's connection is not heard, so the replica does not hear of it.
async fn submitted(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    pump_until(
        peer,
        shared,
        replicas,
        "had its edit numbered",
        |replicas| {
            replicas
                .submissions_of(block)
                .is_some_and(|(submitting, _, submitted)| submitting == 0 && submitted > 0)
        },
    )
    .await;
}

/// The last number of `block`'s order this device's journal holds.
fn this_devices_order(peer: &Peer<MemoryStore>, block: Uuid) -> Option<u64> {
    let journal = peer.sealed_journal(block)?;
    Some(
        journal
            .entries
            .last()
            .map_or(journal.base.sequence, |entry| entry.sequence),
    )
}

/// Steps until this device's journal reaches `sequence` and `block`'s replica holds every edit
/// it was sent in it.
async fn journaled_through(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    sequence: u64,
) {
    heard_until(
        peer,
        shared,
        replicas,
        &format!("journaled every edit through {sequence}"),
        |replicas| {
            this_devices_order(peer, block) == Some(sequence)
                && replicas
                    .status(block)
                    .is_some_and(|status| status.journaled && status.taken > 0)
        },
    )
    .await;
}

/// Sends what this device kept, rejoins every session and sends what sealing before that kept, as
/// the worker's loop does after reconnecting, until `block`'s replica and the server's head both count `expected`.
async fn rejoined_counting(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    expected: i64,
) {
    drain_all(peer, shared, replicas, block).await;
    replicas.reconnect((peer, shared));
    let mut last = (0, 0);
    let reached = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            step(peer, shared, replicas).await;
            if replicas.joining() {
                continue;
            }
            drain_all(peer, shared, replicas, block).await;
            let head = peer.remote_head(block).await.expect("the server answers");
            replicas.heard_head((peer, shared), block, head.expect("the counter has a head"));
            last = (
                counted(peer, shared, replicas, block).await,
                count_on_the_server(peer, block).await,
            );
            if last == (expected, expected) {
                return;
            }
        }
    })
    .await;
    assert!(
        reached.is_ok(),
        "never counted {expected}: the replica and the server's head count {last:?}"
    );
}

/// The count of the server's head of the counter `block`.
async fn count_on_the_server(peer: &Peer<MemoryStore>, block: Uuid) -> i64 {
    use be_type_example_counter::CounterContent;
    let head = peer
        .remote_head(block)
        .await
        .expect("the server answers")
        .expect("the counter has a head");
    let manifest = peer
        .load_head(block, head)
        .await
        .expect("the head is read")
        .manifest;
    let stored = peer
        .load_manifest(&manifest)
        .await
        .expect("the head's content is read");
    CounterContent::from_stored(&stored)
        .expect("the counter decodes")
        .root()
        .value()
}

/// The last local edit `block`'s replica submitted.
fn last_submitted(replicas: &Replicas<Quiet>, block: Uuid) -> u64 {
    replicas
        .submissions_of(block)
        .map_or(0, |(_, _, submitted)| submitted)
}

fn operate(
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    editor: EditorId,
    mirror: &mut be_sdk_type_guest::editor::EditorMirror<Tally>,
    operation: TallyOp,
) {
    let message = mirror
        .operate(None, operation)
        .expect("the editor has content");
    replicas.relay_from_editor(block, editor, message.encode(), std::time::Instant::now());
}

/// The session state past which a test's block restarts its order
/// (`Replicas::restart_limits`), in place of `RESTART_STATE_BYTES`, so the state a restart
/// takes is a few kilobytes.
const RESTART_LIMIT: u64 = 4096;

/// Opens a new `Tally` and restarts its order (a seal of a session state past
/// `RESTART_LIMIT`) while an edit adding 10 is on its way: the server numbers the edit
/// after the restart, every replica passes it over, and its replica submits it again carried
/// over. Returns once the host heard the restart, before it heard the carried edit ordered, with
/// the block and the number of the local edit it holds. The device keeps it as it was
/// carried, and nothing after (`hold_kept_edits`).
async fn carry_an_edit_over_a_restart(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) -> (Uuid, u64) {
    let block = peer
        .create::<Tally>(BlockParent::Root)
        .await
        .expect("the tally is made");
    peer.save(block, &Tally::default(), None)
        .await
        .expect("the empty tally is published");
    replicas.restart_limits.lower(block, RESTART_LIMIT);
    replicas
        .open((peer, shared), block, Tally::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    while replicas.joining() {
        replicas.woken().await;
        replicas.pump((peer, shared)).await;
    }
    let editor = 7;
    let mut mirror = attach_mirror::<Tally>(peer, shared, replicas, block, editor).await;
    // Kept once the edit was carried over, not by an idle pass before.
    replicas.hold_kept_edits = true;

    let grow = RESTART_LIMIT as usize + 1;
    operate(replicas, block, editor, &mut mirror, TallyOp::Grow(grow));
    replicas.pump((peer, shared)).await;
    step_until_replicas(
        peer,
        shared,
        replicas,
        "had the growth ordered",
        |replicas, _| {
            heard_entries_of(peer, block) >= 1
                && replicas
                    .submissions_of(block)
                    .is_some_and(|(submitting, ..)| submitting == 0)
        },
    )
    .await;
    receive_frames(shared, replicas, block, editor, &mut mirror);

    // The seal restarts the order; the edit goes before the replica hears the restart.
    replicas.seal((peer, shared), block, false).await;
    pump_until(
        peer,
        shared,
        replicas,
        "submitted the restart",
        |replicas| {
            replicas
                .submissions_of(block)
                .is_some_and(|(submitting, ..)| submitting == 1)
        },
    )
    .await;
    let grown = last_submitted(replicas, block);
    operate(replicas, block, editor, &mut mirror, TallyOp::Add(10));
    pump_until(peer, shared, replicas, "submitted the edit", |replicas| {
        last_submitted(replicas, block) > grown
    })
    .await;
    let added = last_submitted(replicas, block);
    step_until_replicas(
        peer,
        shared,
        replicas,
        "heard the restart",
        |replicas, _| {
            replicas
                .submissions_of(block)
                .is_some_and(|(_, restarts, _)| restarts >= 1)
        },
    )
    .await;
    assert_eq!(
        replicas.carried_of(block),
        Some((1, vec![added])),
        "the edit as it was carried over the restart is kept"
    );
    replicas.keep_edits(peer).await;

    (block, added)
}

/// Opens a new counter online and adds 1 in it as editor 7, whose submission fails as `failing`
/// as it is written ahead.
async fn edit_that_failed_before_it_was_sent(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    failing: ClientError,
) -> Uuid {
    use be_type_example_counter::CounterContent;
    let block = peer
        .create::<CounterContent>(BlockParent::Root)
        .await
        .expect("the counter is made");
    replicas
        .open((peer, shared), block, CounterContent::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    replicas.pump((peer, shared)).await;
    replicas.attach(block, 7, true);
    let failure = failing.to_string();
    replicas.failing_submit = Some(failing);
    add_to_counter(replicas, block, 7, 1);
    step_until_replicas(peer, shared, replicas, "failed the edit", |_, shared| {
        shared.lock().unwrap().errors == [failure.as_str()]
    })
    .await;
    block
}

/// As a write to a full disk fails.
fn full_disk() -> ClientError {
    ClientError::Store(be_block_store::StoreError::Io(std::io::Error::other(
        "a test",
    )))
}

/// On a device with no connection, restarts the order of a new `Tally` (a seal of a session state
/// past `RESTART_LIMIT`) while an edit adding 10 is on its way from its module, which its replica
/// carries over and submits again; then adds 5, waits until the device holds both in its journal,
/// and opens the block again. The tally counts 15 before and after.
async fn carry_an_edit_never_sent_over_a_restart(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) {
    assert!(!peer.is_attached());
    let block = peer
        .create::<Tally>(BlockParent::Root)
        .await
        .expect("the tally is made");
    peer.save(block, &Tally::default(), None)
        .await
        .expect("the empty tally is saved");
    replicas.restart_limits.lower(block, RESTART_LIMIT);
    replicas
        .open((peer, shared), block, Tally::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    let editor = 7;
    let mut mirror = attach_mirror::<Tally>(peer, shared, replicas, block, editor).await;
    let grow = RESTART_LIMIT as usize + 1;
    operate(replicas, block, editor, &mut mirror, TallyOp::Grow(grow));
    // The first its module took asked for the content (`attach_mirror`).
    let journaled = |replicas: &Replicas<Quiet>, edits: u64| {
        replicas
            .status(block)
            .is_some_and(|status| status.taken > edits && status.journaled)
    };
    step_until_replicas(peer, shared, replicas, "journaled the growth", |held, _| {
        journaled(held, 1)
    })
    .await;
    receive_frames(shared, replicas, block, editor, &mut mirror);

    // The restart is numbered first, and the edit made before its replica hears it.
    replicas.hold_calls(crate::replicas::HeldCall::Submit, 2);
    replicas.seal((peer, shared), block, false).await;
    step_until_replicas(peer, shared, replicas, "made the restart", |held, _| {
        held.held_calls() == 1
    })
    .await;
    operate(replicas, block, editor, &mut mirror, TallyOp::Add(10));
    step_until_replicas(peer, shared, replicas, "made the edit", |held, _| {
        held.held_calls() == 2
    })
    .await;
    replicas.release_calls((peer, shared)).await;
    step_until_replicas(
        peer,
        shared,
        replicas,
        "carried the edit over",
        |held, _| {
            held.carried_of(block)
                .is_some_and(|(restarts, carried)| restarts == 1 && carried.len() == 1)
        },
    )
    .await;
    receive_frames(shared, replicas, block, editor, &mut mirror);
    operate(replicas, block, editor, &mut mirror, TallyOp::Add(5));
    step_until_replicas(peer, shared, replicas, "journaled both edits", |held, _| {
        journaled(held, 3)
    })
    .await;
    assert_eq!(tally_of(peer, shared, replicas, block).await, 15);

    *replicas = Replicas::new(test_modules(be_block_client::Clock::real()).await);
    replicas
        .open((peer, shared), block, Tally::CONTENT_TYPE, true)
        .await
        .expect("the block opens again");
    step_until_replicas(peer, shared, replicas, "loaded again", |held, _| {
        held.status(block)
            .is_some_and(|status| status.undo.is_some())
    })
    .await;
    assert_eq!(tally_of(peer, shared, replicas, block).await, 15);
    let errors = std::mem::take(&mut shared.lock().unwrap().errors);
    assert!(errors.is_empty(), "{errors:?}");
}

/// What `block`'s open replica counts.
async fn tally_of(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) -> i64 {
    let bytes = replicas
        .content((peer, shared), block)
        .await
        .expect("the tally is open");
    Tally::decode(&bytes).expect("the tally decodes").count
}

/// A text block typed in offline, "socks", whose replica, connected again, holds its rejoin for
/// the journaled edit no seal holds, as one whose seal backs off would
/// (`Replicas::rejoined_after_a_seal`): its closing seal takes it.
async fn text_whose_rejoin_is_held(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) -> Uuid {
    use be_block_content::LiveEdit;
    use be_sdk_type_guest::editor::FromEditor;
    use be_type_text::{TextBlock, TextContent};

    let block = peer
        .create::<TextContent>(BlockParent::Root)
        .await
        .expect("the text is made");
    peer.save(block, &TextBlock::of(""), None)
        .await
        .expect("the empty text is published");
    let (connection, token) = (peer.connection(), peer.token());
    peer.detach();

    replicas
        .open((peer, shared), block, TextContent::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    replicas.pump((peer, shared)).await;
    let editor = 7;
    replicas.attach(block, editor, true);
    replicas.pump((peer, shared)).await;
    let content = TextContent::decode(
        &replicas
            .content((peer, shared), block)
            .await
            .expect("the text is open"),
    )
    .expect("the text decodes");
    let typed = TextBlock::insert(&content, 1, 0, b"socks").expect("there is somewhere to type");
    replicas.relay_from_editor(
        block,
        editor,
        FromEditor::Operate {
            gesture: None,
            operation: TextContent::encode_operation(&typed),
        }
        .encode(),
        std::time::Instant::now(),
    );
    replicas.pump((peer, shared)).await;
    replicas.modules.tick_due();
    replicas.pump((peer, shared)).await;
    let status = replicas.status(block).expect("the replica reported");
    assert!(
        status.journaled_taken > status.sealed_taken,
        "the edit is journaled, and no seal holds it"
    );

    peer.attach(connection, token)
        .await
        .expect("the device is connected again");
    replicas.rejoined_after_a_seal(block, status.journaled_taken, status.sealed_taken, false);
    replicas.pump((peer, shared)).await;
    assert!(replicas.joining(), "the rejoin is held");
    block
}

/// What the open text holds now, as its replica shows it.
async fn text_of(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) -> String {
    use be_block_content::BlockContent;
    use be_type_text::{TextBlock, TextContent};

    let bytes = replicas
        .content((peer, shared), block)
        .await
        .expect("the text is open");
    TextBlock::text(&TextContent::decode(&bytes).expect("the text decodes"))
}

/// Pumps until a replica opened since `openings` were noted has joined.
async fn opened_again(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    openings: usize,
) {
    while replicas.openings.len() == openings
        || replicas.joining()
        || replicas.status(block).is_none()
    {
        replicas.woken().await;
        replicas.pump((peer, shared)).await;
    }
    replicas.pump((peer, shared)).await;
}

/// A text block published as `base`, opened offline (`peer` detached) on a manual clock, so no
/// seal comes due, and typed in three times ("a", "b", "c", each at the start) by editor 7: its
/// replica journals the three edits in its made-up session, and no seal holds them. Returns the
/// block, its published head, what reconnects `peer` (`Peer::attach`) and the editor's mirror.
async fn text_typed_offline(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    base: &str,
) -> (
    Uuid,
    CommitId,
    Arc<be_block_client::Connection>,
    String,
    be_sdk_type_guest::editor::EditorMirror<be_type_text::TextContent>,
) {
    use be_type_text::{TextBlock, TextContent};

    let block = peer
        .create::<TextContent>(BlockParent::Root)
        .await
        .expect("the text is made");
    let published = base;
    let base = match peer.save(block, &TextBlock::of(published), None).await {
        Ok(be_block_client::Saved::Published(head)) => head,
        saved => panic!("the text publishes: {saved:?}"),
    };
    let (connection, token) = (peer.connection(), peer.token());
    peer.detach();
    replicas
        .open((peer, shared), block, TextContent::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    replicas.pump((peer, shared)).await;
    let editor = 7;
    let mut mirror = attach_mirror::<TextContent>(peer, shared, replicas, block, editor).await;
    for word in ["a", "b", "c"] {
        type_at_start(replicas, block, editor, &mut mirror, word);
        replicas.pump((peer, shared)).await;
        replicas.modules.tick_due();
        replicas.pump((peer, shared)).await;
        receive_frames(shared, replicas, block, editor, &mut mirror);
    }
    assert_eq!(
        text_of(peer, shared, replicas, block).await,
        format!("cba{published}")
    );
    let status = replicas.status(block).expect("the replica reported");
    assert!(
        status.journaled_taken > status.sealed_taken,
        "the edits are journaled, and no seal holds them"
    );
    (block, base, connection, token, mirror)
}

/// Drains the outbox until it is empty, merging what the drain finds diverged, as the worker's
/// loop does.
async fn drain_all(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    for _ in 0..4 {
        if peer.pending_commits(block).is_empty() {
            break;
        }
        let drained = peer.drain(|_| false).await.expect("the outbox drains");
        for outcome in drained {
            if let be_block_client::Drained::Diverged { remote, .. } = outcome {
                replicas
                    .merge_diverged((peer, shared), block, remote)
                    .await
                    .expect("the block merges");
            }
        }
    }
    assert!(
        peer.pending_commits(block).is_empty(),
        "everything this device kept is sent"
    );
}

/// Has `block`'s replica, which holds edits the server never answered as it reconnects, seal them,
/// and join its session once they are sent.
async fn joins_once_sent(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    pump_until(peer, shared, replicas, "sealed its edits", |replicas| {
        replicas.joins_once_sent(block)
    })
    .await;
    drain_all(peer, shared, replicas, block).await;
    replicas.created((peer, shared));
}

/// The text of the server's head of `block`.
async fn text_on_the_server(peer: &Peer<MemoryStore>, block: Uuid) -> String {
    use be_type_text::{TextBlock, TextContent};

    let head = peer
        .remote_head(block)
        .await
        .expect("the head is read")
        .expect("the block has a head");
    let manifest = peer
        .load_reached(head)
        .await
        .expect("the head is read")
        .manifest;
    let stored = peer
        .load_manifest(&manifest)
        .await
        .expect("the head's content is read");
    TextBlock::text(&TextContent::from_stored(&stored).expect("the text decodes"))
}

/// A tally open online whose editor added 2 and then 3, and the server numbered both:
/// what the connection said since the first was heard, kept from the replica, which has yet to
/// hear its own second entry. Then a reconnect's rejoin, held until the replica reports a head
/// other than the one it is on (`Replicas::hold_until_reported`), as one whose seal has yet to
/// be reported holds it, and the answer is in.
async fn rejoin_held_before_its_own_entry(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) -> (Uuid, Vec<be_block_client::Event>) {
    let block = peer
        .create::<Tally>(BlockParent::Root)
        .await
        .expect("the tally is made");
    peer.save(block, &Tally::default(), None)
        .await
        .expect("the empty tally is published");
    replicas.restart_limits.lower(block, RESTART_LIMIT);
    replicas
        .open((peer, shared), block, Tally::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    step_until_replicas(peer, shared, replicas, "opened the tally", |replicas, _| {
        replicas.status(block).is_some() && !replicas.joining()
    })
    .await;
    let editor = 7;
    let mut mirror = attach_mirror::<Tally>(peer, shared, replicas, block, editor).await;
    // The first is heard as the order numbers it, so the replica knows where the order is.
    operate(replicas, block, editor, &mut mirror, TallyOp::Add(2));
    step_until_replicas(
        peer,
        shared,
        replicas,
        "heard the first edit",
        |replicas, _| replicas.heard_through_of(block).is_some(),
    )
    .await;
    receive_frames(shared, replicas, block, editor, &mut mirror);
    operate(replicas, block, editor, &mut mirror, TallyOp::Add(3));
    replicas.pump((peer, shared)).await;

    // What the server says of the edit is kept, not heard, until its entry was said.
    let mut said = Vec::new();
    let (connection, mut receiver) = EVENTS
        .with(|events| events.borrow_mut().take())
        .expect("the test listens to the connection");
    let numbered = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            tokio::select! {
                () = replicas.woken() => {
                    replicas.pump((peer, shared)).await;
                }
                event = receiver.recv() => {
                    let event = event.expect("the connection stays open");
                    let own = matches!(
                        &event,
                        be_block_client::Event::Sequenced { block: of, .. } if *of == block
                    );
                    said.push(event);
                    if own {
                        return;
                    }
                }
            }
        }
    })
    .await;
    EVENTS.with(|events| *events.borrow_mut() = Some((connection, receiver)));
    assert!(numbered.is_ok(), "the server never numbered the edit");

    replicas.hold_until_reported(block);
    replicas.reconnect((peer, shared));
    replicas.join_answered().await;
    replicas.pump((peer, shared)).await;
    assert!(replicas.joining(), "the rejoin's answer is held");
    (block, said)
}

/// Adds `by` to the open counter `block` as `editor`.
fn add_to_counter(replicas: &mut Replicas<Quiet>, block: Uuid, editor: EditorId, by: i64) {
    use be_block_content::LiveEdit;
    use be_sdk_type_guest::editor::FromEditor;
    use be_type_example_counter::{Counter, CounterContent};
    replicas.relay_from_editor(
        block,
        editor,
        FromEditor::Operate {
            gesture: None,
            operation: CounterContent::encode_operation(&Counter::add(by)),
        }
        .encode(),
        std::time::Instant::now(),
    );
}

/// What the open counter `block` shows: its module answers it after everything sent it before.
async fn counted(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) -> i64 {
    use be_type_example_counter::CounterContent;
    let bytes = replicas
        .content((peer, shared), block)
        .await
        .expect("the counter is open");
    CounterContent::decode(&bytes)
        .expect("the counter decodes")
        .root()
        .value()
}

/// Asserts that nobody was told of a lost edit of `block`, nor of anything that failed.
fn assert_nothing_lost(shared: &Arc<Mutex<Quiet>>, replicas: &Replicas<Quiet>, block: Uuid) {
    let undo = replicas.status(block).and_then(|status| status.undo);
    assert!(
        undo.is_some_and(|undo| undo.lost_edits.is_none()),
        "no edit was lost"
    );
    let errors = std::mem::take(&mut shared.lock().unwrap().errors);
    assert!(errors.is_empty(), "{errors:?}");
}

/// A counter its editor 7 added 1 to, which a seal keeps, and then 2, which the order holds past
/// that seal: the block.
async fn counter_with_an_edit_past_its_seal(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) -> Uuid {
    use be_type_example_counter::CounterContent;
    let block = peer
        .create::<CounterContent>(BlockParent::Root)
        .await
        .expect("the counter is made");
    replicas
        .open((peer, shared), block, CounterContent::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    replicas.pump((peer, shared)).await;
    replicas.attach(block, 7, true);
    add_to_counter(replicas, block, 7, 1);
    step_until_replicas(
        peer,
        shared,
        replicas,
        "journaled the first edit",
        |replicas, _| {
            replicas
                .status(block)
                .is_some_and(|status| status.taken >= 1 && status.journaled)
        },
    )
    .await;
    let before = replicas.status(block).and_then(|status| status.head);
    replicas.seal_later(block, true);
    step_until_replicas(
        peer,
        shared,
        replicas,
        "sealed the first edit",
        |replicas, _| {
            replicas
                .status(block)
                .is_some_and(|status| status.head != before)
        },
    )
    .await;
    add_to_counter(replicas, block, 7, 2);
    step_until_replicas(
        peer,
        shared,
        replicas,
        "journaled the second edit",
        |replicas, _| {
            replicas
                .status(block)
                .is_some_and(|status| status.taken >= 2 && status.journaled)
        },
    )
    .await;
    block
}

/// Restarts the counter's module while every join's answer is held, and adds 4 to `block` once
/// the replica opened again waits for its rejoin's.
async fn add_while_a_restarted_replica_rejoins(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    use be_type_example_counter::CounterContent;
    replicas.hold_rejoins(true);
    replicas.modules.restart_type(CounterContent::CONTENT_TYPE);
    replicas.pump((peer, shared)).await;
    assert!(replicas.joining(), "the replica opened again rejoins");
    add_to_counter(replicas, block, 7, 4);
    step_until_replicas(
        peer,
        shared,
        replicas,
        "held the rejoin's answer",
        |replicas, _| replicas.rejoin_parked(block),
    )
    .await;
}

/// The server numbers each of `by`, added to the counter `block` on the account's laptop, which
/// opens it in its live session for each and then leaves.
async fn add_on_the_laptop(laptop: &Arc<Peer<MemoryStore>>, block: Uuid, by: &[i64]) {
    use be_type_example_counter::CounterContent;
    let shared = Arc::new(Mutex::new(Quiet::default()));
    for by in by {
        let mut laptops = Replicas::new(test_modules(be_block_client::Clock::manual()).await);
        laptops
            .open((laptop, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the laptop opens the counter");
        while laptops.joining() {
            laptops.woken().await;
            laptops.pump((laptop, &shared)).await;
        }
        laptops.attach(block, 9, true);
        let before = last_submitted(&laptops, block);
        add_to_counter(&mut laptops, block, 9, *by);
        pump_until(
            laptop,
            &shared,
            &mut laptops,
            "had its edit numbered",
            |laptops| {
                last_submitted(laptops, block) > before
                    && laptops
                        .submissions_of(block)
                        .is_some_and(|(submitting, ..)| submitting == 0)
            },
        )
        .await;
        laptop
            .connection()
            .leave_session(block)
            .await
            .expect("the laptop leaves");
    }
}

/// As the server refuses to let an account that lost a block join its session.
fn lost_access() -> ClientError {
    ClientError::Refused(
        be_block_protocol::ErrorCode::PermissionDenied,
        "not viewable".into(),
    )
}

/// `peer` hears, as from a tree it reads, that this account's access to `summary`'s block is now
/// `access`: newer than anything the test's server, where it never changed, says of the block.
async fn learn_access(
    peer: &Peer<MemoryStore>,
    summary: &be_block_protocol::BlockSummary,
    access: be_block_graph::Access,
) {
    let known = peer.known_summary(summary.id);
    let changed = known.map_or(summary.changed, |known| known.changed);
    peer.learn(&[be_block_protocol::BlockSummary {
        access,
        changed: changed + 1_000,
        ..summary.clone()
    }])
    .await
    .expect("the summary is taken");
}

/// Waits until the join on its way failed (`Replicas::failing_joins`).
async fn join_failed(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) {
    assert!(replicas.joining(), "a join is on its way");
    pump_until(peer, shared, replicas, "failed to join", |replicas| {
        !replicas.joining()
    })
    .await;
}

/// Waits until the join on its way is taken.
async fn joined(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) {
    heard_until(peer, shared, replicas, "joined", |replicas| {
        !replicas.joining()
    })
    .await;
}

/// Waits until a replica whose join failed, on `clock`, joins again: `seconds` after, not before.
async fn joins_again_after(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    clock: &be_block_client::Clock,
    seconds: u64,
) {
    let last = std::time::Duration::from_secs(1);
    clock.advance(std::time::Duration::from_secs(seconds) - last);
    replicas.pump((peer, shared)).await;
    assert!(!replicas.joining(), "joined again before {seconds} s");
    clock.advance(last);
    step_until_replicas(peer, shared, replicas, "joined again", |replicas, _| {
        replicas.joining()
    })
    .await;
}

/// Rejoins `block`'s session and holds the join's answer (`hold_rejoins`).
async fn rejoin_and_hold(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    replicas.hold_rejoins(true);
    replicas.reconnect((peer, shared));
    heard_until(
        peer,
        shared,
        replicas,
        "held the rejoin's answer",
        |replicas| replicas.rejoin_parked(block),
    )
    .await;
}

/// Lets go of the rejoin held (`rejoin_and_hold`), and waits until its answer was taken.
async fn take_the_rejoin(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
) {
    replicas.hold_rejoins(false);
    pump_until(
        peer,
        shared,
        replicas,
        "took the rejoin's answer",
        |replicas| !replicas.joining(),
    )
    .await;
}

/// The process stops with nothing closed and starts again: opens the counter `block` afresh,
/// with editor 7 attached. The module's calls still out are lost with it.
async fn opened_after_a_crash(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: Replicas<Quiet>,
    block: Uuid,
) -> Replicas<Quiet> {
    use be_type_example_counter::CounterContent;
    drop(replicas);
    let mut replicas = Replicas::new(test_modules(be_block_client::Clock::manual()).await);
    replicas
        .open((peer, shared), block, CounterContent::CONTENT_TYPE, true)
        .await
        .expect("the counter opens again");
    replicas.pump((peer, shared)).await;
    replicas.attach(block, 7, true);
    replicas
}

/// As `opened_after_a_crash`, its join answered no sooner than the replica opens without it: the
/// clock moves on until it does.
async fn opened_early_after_a_crash(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: Replicas<Quiet>,
    block: Uuid,
) -> Replicas<Quiet> {
    drop(replicas);
    let clock = be_block_client::Clock::manual();
    let replicas = Replicas::new(test_modules(clock.clone()).await);
    let mut replicas = opened_early(peer, shared, &clock, replicas, block).await;
    replicas.attach(block, 7, true);
    replicas
}

/// Opens the counter `block` in `replicas`, whose modules go by `clock`, while its join waits.
async fn opened_early(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    clock: &be_block_client::Clock,
    mut replicas: Replicas<Quiet>,
    block: Uuid,
) -> Replicas<Quiet> {
    use be_type_example_counter::CounterContent;
    let waited = async {
        loop {
            clock.advance(crate::EARLY_OPEN);
            tokio::task::yield_now().await;
        }
    };
    tokio::select! {
        opened = replicas.open((peer, shared), block, CounterContent::CONTENT_TYPE, true) => {
            opened.expect("the counter opens again");
        }
        () = waited => {}
    }
    replicas.pump((peer, shared)).await;
    replicas.attach(block, 7, true);
    replicas
}

/// Runs what is out until `block`'s replica is on another head than `before` and this device's
/// journal starts from it.
async fn journal_moved_on(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    before: CommitId,
) {
    pump_until(peer, shared, replicas, "merged the rename", |replicas| {
        let head = replicas.status(block).and_then(|status| status.head);
        let based = peer
            .sealed_journal(block)
            .is_some_and(|journal| journal.base.commit == head);
        based && head != Some(before)
    })
    .await;
}

/// Steps until the counter `block` shows `expected` and the order holds every edit made of it.
async fn journaled_counting(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
    expected: i64,
) {
    let mut last = 0;
    let reached = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            hear(peer, shared, replicas);
            replicas.pump((peer, shared)).await;
            last = counted(peer, shared, replicas, block).await;
            let journaled = replicas
                .status(block)
                .is_some_and(|status| status.journaled);
            if last == expected && journaled {
                return;
            }
            step(peer, shared, replicas).await;
            // Reading the count is an event of its own: what else runs here gets its turn.
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert!(
        reached.is_ok(),
        "never journaled a count of {expected}: it counts {last}, and this device's order is at \
         {:?}",
        this_devices_order(peer, block)
    );
}

/// Drains, joins what waited for a drain (`created`) and steps, as the worker's loop does, until
/// `block`'s replica is in its live session.
async fn joined_after_a_drain(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    let joined = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            drain_all(peer, shared, replicas, block).await;
            replicas.created((peer, shared));
            hear(peer, shared, replicas);
            replicas.pump((peer, shared)).await;
            if replicas.joined_blocks().contains(&block) {
                return;
            }
            step(peer, shared, replicas).await;
        }
    })
    .await;
    assert!(joined.is_ok(), "never joined once its seals were sent");
}

/// Pumps until the seal of what the server ordered, made as the connection drops, waits in the
/// outbox.
async fn sealed_as_it_dropped(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    pump_until(
        peer,
        shared,
        replicas,
        "sealed what the server ordered",
        |replicas| {
            !peer.pending_commits(block).is_empty()
                && replicas
                    .publishing_of(block)
                    .is_some_and(|(publishing, ..)| publishing == 0)
        },
    )
    .await;
}

/// Numbers an edit of a counter offline and stops as in a crash before sealing it, with what the
/// server ordered before it `sealed` or not, then writes the counter with no replica open. Opened
/// again, it takes the next edit, and each counts once here and on the server.
fn written_with_no_replica_open_after_a_crash(sealed: bool) {
    with_test_types_on(
        be_block_client::Clock::manual(),
        |peer, shared, mut replicas| async move {
            use be_type_example_counter::{Counter, CounterContent};
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            if !sealed {
                replicas.hold_calls(crate::replicas::HeldCall::Publish, 1);
            }
            let (connection, token) = (peer.connection(), peer.token());
            peer.detach();
            replicas.disconnected();
            add_to_counter(&mut replicas, block, 7, 4);
            journaled_through(&peer, &shared, &mut replicas, block, 3).await;
            match sealed {
                true => sealed_as_it_dropped(&peer, &shared, &mut replicas, block).await,
                false => {
                    pump_until(
                        &peer,
                        &shared,
                        &mut replicas,
                        "made the seal the crash loses",
                        |replicas| replicas.held_calls() == 1,
                    )
                    .await;
                }
            }
            drop(replicas);
            peer.update_content::<CounterContent, _>(block, async |_| Ok(vec![Counter::add(8)]))
                .await
                .expect("this device writes a head");
            let replicas = Replicas::new(test_modules(be_block_client::Clock::manual()).await);
            let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
            add_to_counter(&mut replicas, block, 7, 16);
            journaled_counting(&peer, &shared, &mut replicas, block, 31).await;
            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            rejoined_counting(&peer, &shared, &mut replicas, block, 31).await;
        },
    );
}

type Doing<'a> = std::pin::Pin<Box<dyn Future<Output = ()> + 'a>>;
/// The modules, doing `change` once they were asked something `after` times. If `misread`, what they
/// describe is a newer version's, which names blocks where this one does not read.
struct Meddling<'a> {
    modules: &'a mut crate::Modules,
    after: usize,
    change: Option<Doing<'a>>,
    misread: bool,
}
impl Meddling<'_> {
    async fn asked(&mut self) {
        if self.after == 0
            && let Some(change) = self.change.take()
        {
            change.await;
        }
        self.after = self.after.saturating_sub(1);
    }
}
impl Open for Meddling<'_> {
    fn logged(&mut self, content_type: Uuid) -> Asked<'_, bool> {
        Box::pin(async move {
            self.asked().await;
            self.modules.logged(content_type).await
        })
    }

    fn content(&mut self, block: Uuid) -> Asked<'_, Result<Option<Vec<u8>>, ClientError>> {
        Box::pin(async move {
            self.asked().await;
            self.modules.content(block).await
        })
    }

    fn readable<'a, S: ObjectStore>(
        &'a mut self,
        peer: &'a Peer<S>,
        read: BlockRead,
    ) -> Asked<'a, Result<Option<Vec<u8>>, ClientError>> {
        Box::pin(async move {
            self.asked().await;
            Open::readable(self.modules, peer, read).await
        })
    }

    fn describe(&mut self, content_type: Uuid, content: Vec<u8>) -> Asked<'_, Option<Description>> {
        Box::pin(async move {
            self.asked().await;
            let misread = self.misread;
            let described = Open::describe(self.modules, content_type, content);
            let mut described = described.await?;
            if misread {
                described.references.clear();
                described.misread = Some(Misread::Newer);
            }
            Some(described)
        })
    }
}
/// `block`'s text names `named`, and nothing else.
async fn name(peer: &Peer<MemoryStore>, block: Uuid, named: &[Uuid]) {
    let url = |block: &Uuid| block_url("https://example.com/", peer.organization(), *block);
    let text = named.iter().map(url).collect::<Vec<_>>().join("\n");
    let head = peer.summary(block).await.expect("it is there").head;
    peer.save(block, &TextBlock::new(text).content(), head)
        .await
        .expect("it is saved");
}
async fn note(peer: &Peer<MemoryStore>, parent: BlockParent) -> Uuid {
    peer.create::<TextContent>(parent)
        .await
        .expect("it is made")
}

/// What the server does with a merge that holds a seal it rejected.
enum MergeEnding {
    Refused,
    Rejected,
    Taken,
}

/// An open replica's seal is rejected for the head another device wrote, and leaves the outbox as
/// a merge of the two still waits there. Once the merge ended so, the replica counts every edit
/// once, as the server does.
fn rejected_as_its_merge_waits(ending: MergeEnding) {
    use be_type_example_counter::{Counter, CounterContent};
    with_another_device(|peer, phone, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let on = peer.local_head(block);
        replicas.keep_all((&peer, &shared)).await;
        replicas.pump((&peer, &shared)).await;
        let kept = peer.pending_commits(block);
        let [seal] = kept[..] else {
            panic!("one seal waits: {kept:?}");
        };

        // Twice, so that the server thins the first away: no history says what the head went from.
        for by in [4, 8] {
            phone
                .update_content::<CounterContent, _>(block, async |_| Ok(vec![Counter::add(by)]))
                .await
                .expect("the other device writes a head");
        }
        let theirs = peer
            .remote_head(block)
            .await
            .expect("the server answers")
            .expect("the counter has a head");
        let mut content = peer
            .open::<CounterContent>(block)
            .await
            .expect("the seal is read")
            .expect("the counter has content");
        content.apply(&Counter::add(4 + 8));
        let merge = be_block_client::Write::encoded(
            CounterContent::CONTENT_TYPE,
            content.parts(),
            Some(theirs),
        )
        .merging(on, seal)
        .journaled(true);
        let Ok(be_block_client::Sealed::Sealed(merge)) = peer.seal(block, merge).await else {
            panic!("the merge is sealed");
        };
        peer.withdraw(block, seal, on)
            .expect("the rejected seal leaves the outbox");
        assert!(peer.taken_back(seal));
        match ending {
            MergeEnding::Refused => {
                let refused = Err(ClientError::Refused(
                    be_block_protocol::ErrorCode::InvalidRequest,
                    "a test".to_owned(),
                ));
                assert!(
                    peer.take_back_refused(block, merge, &refused)
                        .expect("the merge is taken back"),
                    "the server's journal holds its edits"
                );
            }
            // Its head goes back on what it was made on, as `Peer::write` has it.
            MergeEnding::Rejected => peer
                .withdraw(block, merge, Some(seal))
                .expect("the rejected merge leaves the outbox"),
            MergeEnding::Taken => {
                let saved = peer.publish_sealed(block, merge).await;
                assert!(matches!(saved, Ok(be_block_client::Saved::Published(_))));
                assert!(!peer.taken_back(seal) && !peer.left_aside(block, seal));
                assert_eq!(peer.left_head(block, seal), Some(seal));
                for by in [16, 32] {
                    phone
                        .update_content::<CounterContent, _>(block, async |_| {
                            Ok(vec![Counter::add(by)])
                        })
                        .await
                        .expect("the other device writes a head");
                }
                let head = peer.remote_head(block).await.expect("the server answers");
                replicas.heard_head((&peer, &shared), block, head.expect("it has a head"));
                pump_until(
                    &peer,
                    &shared,
                    &mut replicas,
                    "went on to the server's head",
                    |replicas| {
                        let status = replicas.status(block);
                        status.is_some_and(|status| status.head != Some(seal) && status.clean)
                    },
                )
                .await;
                assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 63);
                assert_eq!(count_on_the_server(&peer, block).await, 63);
                return;
            }
        }
        assert_eq!(peer.pending_commits(block), []);
        assert_eq!(
            peer.left_head(block, seal),
            on,
            "the server never took the seal"
        );

        let commits = crate::replicas::unsent_commits(&peer, block);
        replicas.drained(
            (&peer, &shared),
            block,
            matches!(ending, MergeEnding::Refused),
            commits,
        );
        replicas.heard_head((&peer, &shared), block, theirs);
        pump_until(
            &peer,
            &shared,
            &mut replicas,
            "sealed the edit on the server's head",
            |replicas| {
                let status = replicas.status(block);
                let sealed = peer.known_remote_head(block) != Some(theirs);
                assert!(
                    sealed
                        || status.is_none_or(|status| status.head != Some(theirs) || !status.clean),
                    "the edit was dropped as the head's"
                );
                sealed
            },
        )
        .await;
        assert_eq!(count_on_the_server(&peer, block).await, 15);
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 15);
    });
}
