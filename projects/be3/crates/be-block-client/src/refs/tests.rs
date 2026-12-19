use serde::{Serialize, de::DeserializeOwned};

use super::*;

mod a_block_this_account_lost_is_forgotten_once_what_was_set_aside_is_discarded;
mod a_discarded_blocks_edits_are_kept_again_only_on_the_servers_word;
mod a_fork_a_later_build_kept_reads_back_as_it_was;
mod a_kept_log_missing_a_place_reads_back_as_never_kept;
mod a_kept_log_writes_only_what_was_appended;
mod a_key_current_again_after_a_break_is_timed_by_the_next_break;
mod a_ledger_keeps_an_objects_first_note;
mod a_log_fork_is_kept_across_a_reopen_and_the_first_stays;
mod a_rewrite_of_waiting_commits_gives_way_to_a_seal_and_turns_later_seals_onto_it;
mod a_sessions_pin_travels_as_its_schema_bytes;
mod an_unsent_block_made_editable_again_moves_its_revision;
mod discarding_puts_the_head_back_on_the_servers;
mod every_record_reads_back_with_each_option_none_and_some;
mod local_thumbnails_keep_within_their_room_and_go_with_access;
mod more_set_aside_onto_an_unsent_block_moves_its_revision;
mod what_search_let_go_is_kept_across_a_reopen;

/// Writes `value` as a refs row holds it and reads it back, failing unless it reads back to the
/// same bytes.
#[track_caller]
fn reads_back<T: Serialize + DeserializeOwned>(value: &T) {
    let written = encode(value);
    let read: T = decode(&written).expect("the record reads back");
    assert_eq!(
        encode(&read),
        written,
        "the record reads back as it was written"
    );
}

/// As `reads_back`, for a row of a table moved to be-wasm-schema's format (`schema_row`).
#[track_caller]
fn reads_back_schema<T: be_wasm_schema::Encode + for<'any> be_wasm_schema::Decode<'any>>(
    value: &T,
) {
    let written = encode_schema(value);
    let read: T = decode_schema(&written).expect("the record reads back");
    assert_eq!(
        encode_schema(&read),
        written,
        "the record reads back as it was written"
    );
}
