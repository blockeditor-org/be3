use super::*;

/// Discards the local edits of `block`, which this account lost access to.
fn drop_local_edits(refs: &Refs, block: Uuid) {
    let goes = Goes {
        block,
        edits: Some(Until::MayEdit),
        ..Goes::default()
    };
    refs.discard(&[goes], &[]).unwrap();
}

mod a_block_this_account_lost_is_forgotten_once_what_was_set_aside_is_discarded;
mod a_change_of_how_edits_are_kept_raises_their_form;
mod a_damaged_notice_is_told_of_once;
mod a_discarded_blocks_edits_are_kept_again_only_on_the_servers_word;
mod a_fork_a_later_build_kept_reads_back_as_it_was;
mod a_kept_log_a_place_of_which_does_not_read_is_had_again;
mod a_kept_log_missing_a_place_reads_back_as_never_kept;
mod a_kept_log_writes_only_what_was_appended;
mod a_key_current_again_after_a_break_is_timed_by_the_next_break;
mod a_ledger_keeps_an_objects_first_note;
mod a_log_fork_is_kept_across_a_reopen_and_the_first_stays;
mod a_place_key_begins_with_its_blocks_own_and_every_key_reads_back;
mod a_publish_from_a_build_that_wrote_journals_another_way_goes_without_them;
mod a_rewrite_of_waiting_commits_gives_way_to_a_seal_and_turns_later_seals_onto_it;
mod a_row_keyed_as_a_newer_build_does_is_refused_as_newer;
mod a_row_that_does_not_read_costs_no_more_than_what_it_is_of;
mod a_sent_lowering_another_build_kept_is_known_by_its_records;
mod a_tables_number_never_changes;
mod an_edit_set_aside_or_restored_leaves_the_head_on_what_was_made_since;
mod an_unnamed_objects_row_goes_if_damaged_and_stays_if_newer;
mod an_unsent_block_made_editable_again_moves_its_revision;
mod damaged_edits_close_their_block_until_they_are_discarded_with_all_not_saved;
mod discarding_puts_the_head_back_on_the_servers;
mod each_table_no_kept_device_has_a_row_of_reads_one_written_before;
mod edits_a_newer_build_kept_stay_for_it;
mod edits_are_not_set_aside_over_damaged_ones;
mod every_older_database_is_brought_to_the_schema;
mod every_record_reads_back_with_each_option_none_and_some;
mod local_thumbnails_keep_within_their_room_and_go_with_access;
mod more_set_aside_onto_an_unsent_block_moves_its_revision;
mod one_blocks_unread_remote_head_keeps_no_others_from_being_written;
mod only_a_seal_the_servers_journal_holds_is_taken_back;
mod what_a_newer_build_kept_stays_whatever_is_had_again;
mod what_a_newer_build_says_beside_a_session_or_contacts_is_written_back;
mod what_search_let_go_is_kept_across_a_reopen;
mod what_waits_is_written_with_the_next_write_that_may_not_or_not_at_all;
mod what_waits_unsent_starts_its_time_again_as_access_is_lost_again;

/// Writes `value` as a refs row holds it and reads it back, failing unless it reads back to the
/// same bytes.
#[track_caller]
fn reads_back<T: be_wasm_schema::Encode + for<'any> be_wasm_schema::Decode<'any>>(value: &T) {
    let written = encode(value);
    let read: T = decode(&written).expect("the record reads back");
    assert_eq!(
        encode(&read),
        written,
        "the record reads back as it was written"
    );
}
