use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use be_block_content::{BlockContent, BlockMetadata, ContentError, Signer};
use be_block_graph::BlockParent;
use be_block_protocol::Listing;
use be_block_store::{Keyring, MemoryStore, ObjectStore, StoreError};
use be_lib_parts::{ChunkerConfig, Hash};
use be_server::Running;
use uuid::Uuid;

use super::*;
use be_block_graph::Access;
use be_block_keys::RecoverySecret;
use be_block_keys::{Admits, PublicIdentity};
use be_block_keys::{Authority, Entry, Grant, Level, Record, RecoveryPhrase, Reduced, Step};
use be_block_keys::{CarriedKey, EntryHash, Heads, Party, RecoveryPublic};
use be_block_protocol::KeyKind;
use be_block_protocol::{KeyRow, KeySet, WrappedBy, WrappedKey};
use be_type_image::{ImageContent, ImageHeader};
use be_type_text::{TextBlock, TextContent};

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

/// Uploads `objects` as `Peer::push` does, without keeping them on the device: asks for URLs,
/// then PUTs each object's bytes.
async fn upload(peer: &Peer<MemoryStore>, objects: Vec<Vec<u8>>) -> Result<(), ClientError> {
    let lengths = objects
        .iter()
        .map(|bytes| be_block_protocol::ObjectLength {
            hash: be_lib_parts::Hash::of(bytes),
            length: Some(bytes.len() as u64),
        })
        .collect();
    let urls = crate::ask(be_block_protocol::write::<
        Vec<Option<be_block_protocol::UploadUrl>>,
        _,
    >(
        &peer.connection(),
        Some(peer.organization()),
        be_block_protocol::Op::ReserveUploads(lengths),
    ))
    .await?;
    for (url, bytes) in urls.into_iter().zip(objects) {
        let Some(url) = url else {
            continue;
        };
        let headers: Vec<(String, String)> = url
            .headers
            .into_iter()
            .map(|header| (header.name, header.value))
            .collect();
        crate::http::put(&url.url, &headers, bytes, None)
            .await
            .map_err(|error| ClientError::Disconnected(error.to_string()))?;
    }
    Ok(())
}

mod a_banned_member_is_refused_until_a_grant_lifts_the_ban;
mod a_block_a_shared_one_links_to_shows_only_that_it_exists;
mod a_block_deleted_after_its_folder_was_listed_is_listed_only_as_deleted_offline;
mod a_block_file_brings_no_thumbnail;
mod a_block_file_reads_back_whole_and_says_why_when_it_does_not;
mod a_block_file_with_another_blocks_entry_after_its_own_does_not_read;
mod a_block_known_only_through_a_reference_is_told_when_it_changes;
mod a_block_made_offline_keeps_its_edits_when_read_before_it_is_sent;
mod a_block_made_offline_takes_the_access_the_server_will_give_it;
mod a_block_made_offline_under_a_scope_the_server_claims_is_set_aside;
mod a_block_made_offline_where_access_was_lost_is_offered_and_restored_once_it_returns;
mod a_block_made_under_one_whose_keys_cannot_be_asked_for_is_not_locked;
mod a_block_made_while_an_escrow_key_is_minted_wraps_under_the_one_the_server_holds;
mod a_block_moved_back_into_a_scope_takes_what_was_made_below_it_meanwhile;
mod a_block_moved_out_of_a_listed_folder_is_listed_where_it_went_offline;
mod a_block_moved_out_of_an_owner_only_block_is_escrowed_as_any_shared_one;
mod a_block_moved_to_another_workspace_is_rewrapped_and_given_a_fresh_key;
mod a_block_named_then_written_offline_keeps_the_metadata_it_was_sealed_with;
mod a_block_opened_offline_that_someone_else_made_keeps_their_root;
mod a_block_placed_in_a_folder_after_it_was_listed_is_listed_there_offline;
mod a_block_referencing_too_many_blocks_is_refused;
mod a_block_restored_into_a_scope_rotated_while_it_was_in_the_trash_is_wrapped_under_its_new_key;
mod a_block_s_ownership_moves_and_its_old_owner_grants_no_more;
mod a_block_sent_after_a_new_escrow_key_is_wrapped_under_it;
mod a_block_the_server_claims_moved_into_anothers_workspace_is_carried_nowhere;
mod a_block_the_server_lacks_keeps_its_head_when_set_aside;
mod a_block_the_server_places_under_a_contacts_scope_is_wrapped_under_nothing_there;
mod a_block_the_server_refused_to_make_is_not_listed_offline;
mod a_block_the_server_says_is_open_inside_is_sealed_to_no_contact;
mod a_block_this_account_makes_on_another_device_after_a_discard_pins_its_root;
mod a_block_this_account_may_not_view_has_no_head;
mod a_block_whose_creation_is_taken_as_the_server_answers_that_it_is_not_there_is_kept;
mod a_block_whose_edit_was_set_aside_as_its_author_was_demoted_takes_the_next_one;
mod a_block_whose_journal_does_not_open_leaves_the_others_read;
mod a_block_whose_key_is_gone_is_discarded_with_nothing_damaged;
mod a_block_whose_log_can_not_be_judged_takes_nothing_of_it_from_the_server;
mod a_block_whose_root_the_server_swaps_is_refused;
mod a_bound_agent_lowered_to_view_still_opens_its_block;
mod a_carried_block_made_again_before_it_is_sent_keeps_its_keys;
mod a_change_the_server_refuses_leaves_the_rest_of_the_outbox_to_send;
mod a_chats_imported_history_survives_a_second_export_and_import;
mod a_chunk_a_named_part_shares_survives_a_collection;
mod a_claim_moves_the_lease_and_the_old_holders_next_seal_is_rejected;
mod a_clock_too_far_ahead_of_the_servers_is_told_until_a_measurement_is_believed;
mod a_collection_costs_the_same_however_long_the_blocks_history_is;
mod a_collection_writes_what_waits_before_it_removes_anything;
mod a_commit_names_the_log_head_it_was_made_on_and_a_reader_compares_it;
mod a_commit_withdrawn_late_leaves_the_head_where_it_was_settled_or_set_aside;
mod a_connect_nobody_answers_times_out;
mod a_connection_asked_to_close_is_closed_to_everyone_at_once;
mod a_connection_outlives_a_stall_of_this_process;
mod a_contact_connected_again_by_a_new_link_outranks_every_devices_pin;
mod a_contact_is_kept_in_the_one_format;
mod a_contact_is_named_by_the_card_it_verified_not_the_servers_row;
mod a_contact_made_on_one_device_is_read_by_another_from_the_accounts_block;
mod a_contact_taken_and_removed_in_one_pass_stays_removed_whatever_is_replayed;
mod a_contact_the_log_never_names_hands_over_a_key_only_with_edit_from_above;
mod a_contact_the_server_lists_as_granted_with_no_record_is_sealed_nothing;
mod a_contact_who_renames_shows_the_new_name_and_a_forged_one_shows_nothing;
mod a_contact_whose_key_changes_outran_the_mailbox_is_not_confirmed_until_linked_again;
mod a_contacts_key_the_server_rolls_back_stays_the_newest_one_seen;
mod a_contacts_log_head_is_taken_only_under_its_verified_key;
mod a_contacts_name_card_kept_under_a_replaced_key_gives_way_to_the_new_keys;
mod a_contacts_row_a_new_phrase_could_not_seal_again_outlasts_it;
mod a_contacts_seal_waits_on_a_log_short_of_what_was_kept;
mod a_copied_artifact_follows_only_a_source_copied_with_it;
mod a_creation_another_device_of_the_account_made_first_keeps_its_root;
mod a_creation_discarded_unsent_lets_its_root_go;
mod a_creation_sent_while_its_scope_is_rotated_ends_under_the_new_epoch;
mod a_creation_set_aside_expires_only_where_a_summary_says_access_is_lost;
mod a_creation_the_disk_refuses_leaves_nothing_and_can_be_made_again;
mod a_creation_the_server_refuses_is_set_aside_and_nothing_waits_behind_it;
mod a_creation_waiting_as_its_scope_is_outdated_goes_up_under_a_new_epoch;
mod a_damaged_creation_the_server_took_unheard_is_settled_not_discarded;
mod a_damaged_note_of_an_object_goes_and_the_device_opens;
mod a_data_key_a_revoked_member_makes_up_is_never_written_under;
mod a_debug_print_shows_no_key;
mod a_definition_the_server_refuses_leaves_the_block_as_the_server_has_it;
mod a_demoted_administrator_who_seals_a_made_up_escrow_key_installs_nothing;
mod a_demoted_administrator_with_the_server_reads_nothing_written_after_the_demotion;
mod a_demotion_hidden_from_an_organization_path_names_no_administrator;
mod a_descent_costs_the_same_however_long_the_blocks_history_is;
mod a_descent_is_told_without_an_ancestor_that_cannot_be_fetched;
mod a_device_following_a_tree_hears_another_devices_publish;
mod a_device_moves_the_head_its_account_shares_forward_only_over_one_that_agrees;
mod a_device_on_a_replaced_phrase_leaves_a_rotation_to_the_new_one;
mod a_device_reads_every_page_of_its_keys;
mod a_device_shown_a_kind_still_open_seals_the_new_epoch_to_no_contact;
mod a_device_shown_a_log_without_a_revocation_seals_the_new_epoch_to_no_one;
mod a_device_shown_an_administrator_not_yet_demoted_seals_them_no_new_escrow_key;
mod a_device_that_knows_a_head_only_from_its_summary_saves_on_it_offline;
mod a_device_that_read_fewer_key_changes_never_rolls_a_contact_back;
mod a_device_that_starts_offline_reads_and_lists_what_it_saved;
mod a_device_that_starts_offline_reads_what_another_wrote_over_its_own;
mod a_drain_costs_the_same_however_long_the_blocks_history_is;
mod a_file_added_to_a_shared_folder_opens_and_saves_for_who_it_was_shared_with;
mod a_file_not_sent_yet_stays_with_what_was_saved_before_the_damage;
mod a_folder_listed_again_answers_offline_as_of_the_newer_listing;
mod a_folder_of_blocks_with_large_metadata_reads_in_answers_that_fit_a_frame;
mod a_folder_read_again_while_thousands_of_operations_wait_reads_only_its_blocks_own;
mod a_folder_shared_with_a_contact_opens_for_them_alone;
mod a_folder_taken_back_leaves_no_name_on_the_device;
mod a_folder_too_large_for_one_part_imports_with_its_new_ids;
mod a_full_organization_still_takes_its_policies_and_lets_go_of_blocks;
mod a_grantee_inside_a_workspace_writes_once_an_editor_above_tends_after_a_demotion;
mod a_grantee_who_is_not_a_contact_gets_the_key_by_the_log;
mod a_grantee_who_never_signed_retires_its_old_key_too;
mod a_guest_a_share_link_admits_is_named_only_itself;
mod a_guest_makes_only_its_own_shell_and_it_goes_when_the_guest_does;
mod a_guest_sees_no_members_or_settings_and_leaves_with_its_last_grant;
mod a_head_another_account_made_up_leaves_the_log_writable;
mod a_held_history_lists_a_commit_fetched_after_a_listing_missed_it;
mod a_held_history_lists_again_what_a_head_moved_away_from_and_back_to;
mod a_held_history_lists_both_sides_of_a_merge;
mod a_history_is_listed_newest_first_online_and_offline;
mod a_history_listed_again_as_commits_arrive_is_the_whole_history;
mod a_history_listed_as_it_thins_matches_one_listed_whole;
mod a_history_listing_lets_go_of_the_least_recently_listed_alone;
mod a_host_and_a_member_whose_access_comes_from_above_meet;
mod a_host_change_held_during_a_join_and_older_than_its_answer_is_dropped;
mod a_join_dropped_unanswered_holds_none_of_its_sessions_events;
mod a_join_link_lets_its_opener_join_the_host_and_read_nothing_stored;
mod a_join_link_opener_refuses_a_log_the_server_makes_up;
mod a_join_member_checks_a_hosts_log_once_per_join;
mod a_join_member_refuses_a_host_the_server_makes_up;
mod a_joiner_whose_grant_was_revoked_is_refused_by_the_host;
mod a_journal_entry_whose_write_failed_is_written_with_the_next;
mod a_journal_rebased_past_what_it_heard_numbers_on_from_its_base;
mod a_kept_contact_a_later_build_wrote_is_kept_as_it_is;
mod a_kept_record_that_does_not_read_keeps_its_scope_from_opening_until_forgotten;
mod a_key_a_contact_may_not_send_stays_refused_across_the_readers_new_phrase;
mod a_key_a_contact_may_not_send_stays_refused_once_sealed_again_after_its_key_change;
mod a_key_a_contact_sealed_before_its_chain_broke_is_sealed_again_after_a_new_link;
mod a_key_a_contact_sealed_between_two_of_its_new_phrases_opens_once_both_are_followed;
mod a_key_a_contact_sealed_to_a_replaced_phrase_before_its_own_new_one_opens_with_the_new_one;
mod a_key_a_contact_sealed_to_a_replaced_phrase_opens_after_the_two_link_again;
mod a_key_a_contact_seals_after_their_revocation_is_not_taken;
mod a_key_a_stranger_sealed_as_it_took_a_new_phrase_is_sealed_again;
mod a_key_a_stranger_sealed_as_its_reader_took_a_new_phrase_reaches_the_new_one;
mod a_key_an_editor_escrowed_is_vouched_for_by_its_blocks_log;
mod a_key_an_editor_made_is_vouched_for_by_its_blocks_log;
mod a_key_change_reaches_a_contact_offline_and_is_read_from_its_mailbox;
mod a_key_judged_while_the_log_it_goes_by_is_being_read_waits_for_the_read;
mod a_key_naming_a_head_the_log_does_not_reach_waits_for_it;
mod a_key_nobody_opens_leaves_the_account_free_to_take_a_new_phrase;
mod a_key_of_a_block_closed_to_the_reader_outlasts_its_new_phrase;
mod a_key_opened_from_escrow_arrives_and_unlocks_its_block;
mod a_key_opened_through_a_chain_longer_than_any_tree_is_outdated;
mod a_key_sealed_after_the_block_was_listed_unlocks_it;
mod a_key_sealed_between_staging_and_the_last_write_refuses_the_move;
mod a_key_sealed_by_a_contact_verified_later_arrives_as_it_is_verified;
mod a_key_sealed_for_a_grant_the_server_refuses_reaches_no_one;
mod a_key_sealed_to_a_phrase_the_reader_replaced_opens_with_the_new_one;
mod a_key_sealed_to_a_replaced_phrase_by_a_contact_known_to_hold_the_new_one_is_refused;
mod a_key_the_server_labels_as_the_organizations_settings_never_seals_another_block;
mod a_key_the_server_or_a_stranger_seals_to_a_member_is_never_used;
mod a_key_the_server_wraps_under_the_settings_key_and_names_current_seals_nothing;
mod a_key_waits_while_its_logs_root_is_only_its_senders_word;
mod a_key_waits_while_the_log_hides_whom_it_lowered;
mod a_key_waits_while_the_log_hides_whose_phrase_was_replaced;
mod a_key_wrapped_under_the_settings_key_seals_no_other_block;
mod a_kind_opened_on_authority_from_above_is_offered_to_contacts_inside;
mod a_kind_opened_then_closed_is_sealed_to_no_contact;
mod a_large_block_saved_after_a_small_change_uploads_only_what_changed;
mod a_large_image_is_read_by_span_without_downloading_all_of_it;
mod a_link_accepted_after_the_server_serves_an_older_contact_record_outranks_this_devices_pin;
mod a_link_for_one_made_while_allowed_is_refused_once_nothing_is_shared_outside;
mod a_listed_block_this_device_may_no_longer_know_of_is_left_out_offline;
mod a_listing_answered_before_a_creation_sent_meanwhile_keeps_the_block;
mod a_listing_answered_before_a_refused_move_keeps_the_block_where_it_is;
mod a_local_account_keeps_what_it_makes_as_final_with_no_server;
mod a_local_account_says_what_waits_damaged_and_loses_no_block_to_it;
mod a_local_accounts_block_keeps_its_keys_and_commits_on_a_server_off_it_and_on_it_again;
mod a_local_accounts_block_whose_summary_does_not_read_is_not_missing;
mod a_local_accounts_key_that_does_not_read_closes_what_it_opens;
mod a_local_accounts_log_is_numbered_on_the_device;
mod a_local_move_into_the_blocks_own_descendant_is_refused;
mod a_log_appended_offline_is_sent_in_order_once_the_device_reconnects;
mod a_log_entry_made_offline_is_sent_under_a_key_one_revoked_meanwhile_never_gets;
mod a_log_entry_waits_for_a_key_on_its_way_however_many_drains_it_takes;
mod a_log_entry_waits_for_who_may_make_its_new_key_however_many_drains_it_takes;
mod a_log_entry_whose_new_key_never_comes_is_given_back_after_some_drains;
mod a_log_found_behind_while_it_is_read_is_read_again;
mod a_log_that_cites_one_stopped_at_a_newer_builds_record_is_not_called_forged;
mod a_log_that_does_not_arrive_holds_back_only_the_block_it_judges;
mod a_log_that_grows_while_heads_are_compared_is_read_again;
mod a_log_the_server_cut_or_forked_is_reported_and_not_taken;
mod a_long_chat_is_imported_a_message_at_a_time_and_kept_whole;
mod a_long_listing_is_read_page_by_page;
mod a_long_send_of_log_entries_ends_under_a_key_one_revoked_meanwhile_never_gets;
mod a_lowering_another_build_sent_that_did_not_land_is_told_not_sent_again;
mod a_lowering_sent_again_once_the_server_holds_it_is_answered_as_appended;
mod a_lowering_shown_past_a_paths_last_whole_entry_is_not_forgotten;
mod a_lowering_this_device_appended_outdates_its_epochs_before_any_log_shows_it;
mod a_lowering_this_device_appended_to_the_organizations_log_outdates_its_epochs_before_any_log_shows_it;
mod a_manager_who_does_not_open_a_blocks_scope_makes_it_no_other;
mod a_managers_revocation_on_a_block_above_whose_write_was_lost_is_sent_again;
mod a_member_removal_whose_write_was_lost_and_is_refused_when_sent_again_is_told_to_have_not_gone_through;
mod a_member_served_the_organizations_log_short_of_a_demotion_escrows_and_seals_nothing_to_them;
mod a_member_taking_a_new_phrase_signs_that_it_retires_a_member;
mod a_member_the_server_adds_is_listed_as_signed_in_by_no_one;
mod a_member_who_roots_a_block_they_do_not_hold_is_taken_only_weakly;
mod a_member_with_view_is_served_no_other_members_grant;
mod a_merge_keeps_in_history_what_waits_only_where_it_goes_in_its_place;
mod a_merge_left_waiting_is_sent_once_the_device_reconnects;
mod a_merge_on_a_local_commit_under_a_made_up_key_is_set_aside_not_uploaded;
mod a_merge_sealed_on_a_commit_sealed_again_meanwhile_holds_the_replacements_objects;
mod a_message_with_no_key_yet_whose_writer_may_no_longer_write_is_given_back;
mod a_move_refused_to_an_editor_drops_only_the_move;
mod a_name_given_offline_is_sealed_again_once_its_scope_is_outdated;
mod a_name_given_offline_with_no_key_to_seal_it_is_set_aside_alone;
mod a_new_device_opens_a_company_organization_from_the_pin_in_the_accounts_block;
mod a_new_phrase_in_an_organization_log_the_server_labels_a_blocks_says_it_may_administer;
mod a_new_phrase_is_taken_by_an_account_offered_a_block_or_banned_from_one;
mod a_new_phrase_leaves_the_old_one_unable_to_read_the_accounts_next_commit;
mod a_new_phrase_on_an_account_that_never_made_its_account_block_seals_that_blocks_key_too;
mod a_new_phrase_too_large_for_one_write_goes_in_parts;
mod a_note_made_again_as_it_was_sent_moves_to_another_workspace;
mod a_note_made_offline_where_nothing_is_any_more_is_set_aside;
mod a_note_moved_out_of_an_unsent_folder_is_made_where_it_is_now;
mod a_notification_is_sealed_in_the_one_format;
mod a_notification_opens_only_for_the_blocks_members;
mod a_notification_sealed_under_another_blocks_key_is_refused;
mod a_page_checked_against_a_head_that_moved_meanwhile_is_read_again;
mod a_page_no_longer_shared_is_shared_again_by_a_manager_who_came_later;
mod a_part_one_scopes_kept_edits_name_survives_another_scopes_collection;
mod a_part_only_a_stash_made_offline_names_survives_a_collection;
mod a_part_only_an_older_commit_names_survives_a_collection;
mod a_part_only_journal_entries_name_survives_collections_until_they_seal;
mod a_part_only_kept_edits_name_survives_collections_until_they_seal;
mod a_part_put_for_an_operation_is_saved_by_another_member_without_uploading_it;
mod a_part_written_in_pieces_is_saved_and_read_by_another_device;
mod a_pin_a_newer_build_made_is_left_alone_and_its_fields_go_on;
mod a_pin_and_a_kept_link_are_kept_in_the_one_format;
mod a_policy_outside_the_organizations_settings_is_not_enforced;
mod a_prefix_root_whose_proof_does_not_check_is_the_server_misbehaving;
mod a_publish_the_server_refuses_as_invalid_is_set_aside_not_sent_again;
mod a_rate_passes_by_itself_and_a_limit_on_how_much_there_may_be_does_not;
mod a_read_of_a_tree_that_fails_at_a_missing_key_leaves_its_follower_told_of_the_next_change;
mod a_read_sent_before_a_newer_lowering_leaves_its_log_unsure;
mod a_read_the_server_is_long_at_work_on_is_waited_for;
mod a_read_the_server_never_answers_fails_while_its_connection_goes_on;
mod a_read_while_a_lowering_to_the_log_is_in_flight_sends_nothing_again;
mod a_reader_cannot_read_a_block_moved_out_of_what_they_were_shared;
mod a_reader_granted_by_an_administrator_checks_its_path_through_the_organizations;
mod a_reader_granted_from_above_checks_its_grant_on_the_ancestors_path;
mod a_reader_granted_from_above_checks_its_grant_past_a_revocation_above;
mod a_reader_raised_to_edit_writes_under_a_key_a_stranger_made;
mod a_reader_taken_off_a_workspace_cannot_read_what_is_written_after;
mod a_real_clock_places_an_instant_ahead_of_now_that_far_ahead;
mod a_rebased_journal_reads_back_on_its_base_with_what_came_after;
mod a_record_found_forged_is_not_asked_about_again;
mod a_record_the_old_key_signs_after_a_new_phrase_is_refused;
mod a_record_the_server_replays_after_a_removal_does_not_bring_the_contact_back;
mod a_redaction_is_told_to_the_logs_followers;
mod a_redaction_made_while_a_device_was_away_is_told_as_it_reconnects;
mod a_refused_blocks_key_is_held_though_its_row_does_not_read;
mod a_refused_move_with_a_definition_behind_it_puts_the_block_back_at_once;
mod a_relay_sealed_under_another_blocks_key_is_refused;
mod a_removal_a_read_of_another_log_shows_landed_joins_what_a_withheld_log_already_awaits;
mod a_rename_made_offline_keeps_what_another_device_wrote;
mod a_renewal_covers_a_block_moved_offline_into_an_unsent_folder;
mod a_renewal_covers_a_block_set_aside_as_someone_elses;
mod a_renewal_covers_a_block_whose_creation_the_server_took_unheard;
mod a_reordered_reference_list_keeps_its_new_order;
mod a_request_fails_once_a_ping_goes_unanswered;
mod a_request_on_a_link_gone_silent_fails_without_waiting_for_the_idle_ping;
mod a_request_stuck_in_a_full_socket_fails_once_the_server_goes_silent;
mod a_reset_gives_way_to_what_another_device_saved_meanwhile;
mod a_reset_kept_in_the_outbox_lands_after_a_restart;
mod a_restarted_device_reads_only_what_was_appended_to_a_log_it_kept;
mod a_restarted_device_refuses_a_log_rewritten_under_what_it_kept;
mod a_restarted_device_served_a_log_before_a_revocation_it_held_writes_under_no_made_up_key;
mod a_retired_secret_opens_only_what_a_contact_that_may_hold_its_key_seals;
mod a_retirement_staged_for_an_offer_withdrawn_since_is_left_out;
mod a_revocation_above_commits_to_the_logs_below_however_its_subject_races_it;
mod a_revocation_the_server_makes_is_signed_into_the_log_by_a_manager;
mod a_save_keeps_defined_metadata_it_does_not_know_and_drops_stale_derived_metadata;
mod a_save_under_an_epoch_the_log_outdates_rotates_first;
mod a_save_under_way_as_what_waits_is_discarded_as_damaged_is_dropped_with_it;
mod a_save_whose_references_only_come_in_another_order_makes_no_head;
mod a_seal_replaced_as_a_new_phrase_is_taken_is_never_put_back;
mod a_seal_that_leaves_out_a_new_child_makes_a_head_though_it_changes_nothing;
mod a_seal_whose_journal_base_the_server_never_takes_goes_without_it;
mod a_sealer_seals_again_once_the_reader_ends_a_broken_chain_by_a_link_of_its_own;
mod a_second_administrator_edits_the_organizations_settings;
mod a_server_that_serves_a_contacts_older_name_card_takes_back_no_rename;
mod a_servers_address_has_one_form_and_its_gateways_token_goes_only_there;
mod a_share_link_admits_only_members_unless_the_policy_lets_it_admit_guests;
mod a_share_link_admitting_one_in_the_personal_organization_opens_for_one_member;
mod a_share_link_admitting_one_opens_for_its_first_opener_alone;
mod a_share_link_grants_view_to_an_account_no_one_granted;
mod a_share_link_is_handed_and_kept_in_the_one_format;
mod a_share_link_opened_after_a_rotation_unlocks_once_an_editor_tends;
mod a_shared_head_is_kept_in_the_one_format;
mod a_shared_head_no_verified_key_signed_is_replaced_and_keeps_no_verdict;
mod a_signature_is_verified_by_a_contacts_key_pinned_from_the_server_or_refused;
mod a_signed_log_is_carried_as_history_with_the_commits_that_name_it;
mod a_stale_card_does_not_make_a_replaced_signing_key_current;
mod a_stale_save_is_rejected_with_the_head_to_merge_against;
mod a_strangers_secret_never_replaces_a_vouched_key_under_its_id;
mod a_submission_reaches_every_participant_numbered_and_sealed;
mod a_summary_read_before_a_blocks_first_publish_never_takes_its_head_away;
mod a_summary_read_before_a_move_was_taken_shows_the_move;
mod a_summary_read_before_a_publish_never_brings_back_the_name_a_waiting_rename_changed;
mod a_summary_read_before_a_publish_never_brings_back_the_old_head;
mod a_summary_read_before_a_rotation_never_brings_back_the_old_key;
mod a_summary_read_while_a_move_waits_to_be_sent_shows_the_move;
mod a_summary_that_does_not_read_is_listed_again_from_the_server;
mod a_tail_the_server_makes_up_after_a_proof_path_is_not_kept;
mod a_tail_the_server_makes_up_is_refused;
mod a_transfer_ends_with_its_connection_lost_or_closed;
mod a_waiting_commit_that_does_not_read_is_offered_to_discard;
mod a_waiting_commit_the_server_took_and_let_go_of_is_not_damaged;
mod a_watched_folder_gaining_thousands_of_children_writes_in_proportion_to_them;
mod a_workspace_handed_from_one_account_to_another_takes_what_a_local_account_made_of_it;
mod a_workspace_made_offline_reaches_the_server_with_its_keys;
mod a_workspace_not_kept_for_offline_use_is_forgotten_but_its_unsent_edits_stay;
mod a_wrap_the_server_seals_to_the_escrow_carries_no_root_anyone_trusts;
mod a_write_refused_every_time_gives_up_contended_after_the_attempts;
mod a_write_refused_twice_lands_on_what_it_read_third;
mod a_write_the_outbox_sends_at_the_same_time_is_taken_once;
mod accepting_an_invitation_signs_the_member_in_with_no_administrator_online;
mod an_account_is_carried_whole_or_not_at_all;
mod an_account_removed_from_an_organization_takes_a_new_phrase;
mod an_accounts_devices_compare_log_heads_through_its_block;
mod an_administrator_edits_policies_another_administrator_made;
mod an_administrator_made_after_a_demotion_opens_the_settings;
mod an_administrator_reads_a_workspace_nobody_shared_with_them;
mod an_administrator_revokes_an_invitation_it_made;
mod an_administrator_whose_refs_refused_a_demotion_s_awaited_row_keeps_the_organization_unsure_until_it_is_kept;
mod an_administrators_device_shares_the_settings_with_the_server_again_when_it_connects;
mod an_administrators_new_phrase_leaves_the_server_reading_the_policies;
mod an_administrators_removal_that_landed_with_its_answer_lost_is_awaited_in_every_log_it_lowered;
mod an_administrators_removal_whose_write_was_lost_is_sent_again_by_a_read_of_the_organization;
mod an_administrators_removal_whose_write_was_lost_while_the_organization_moved_on_is_told_for_every_log;
mod an_administrators_revocation_on_the_organizations_authority_whose_write_was_lost_is_sent_again;
mod an_answer_that_is_no_greeting_is_a_lost_connection_not_another_build;
mod an_append_told_after_a_page_from_the_start_moved_the_head_past_it_is_still_handed_on;
mod an_artifact_is_a_backref_of_the_block_it_describes;
mod an_awaited_lowering_shown_past_a_paths_last_whole_entry_is_still_awaited;
mod an_earlier_join_answers_for_the_session_once_the_newer_is_dropped;
mod an_edit_made_offline_across_a_demotion_is_sealed_again_under_a_key_the_demoted_never_get;
mod an_edit_made_offline_across_a_removal_is_sealed_again_under_a_key_the_removed_never_get;
mod an_edit_made_offline_by_an_author_demoted_since_stays_set_aside;
mod an_edit_made_offline_under_a_made_up_key_is_sealed_again_under_a_key_bob_never_gets;
mod an_edit_sealed_online_is_saved_though_the_server_never_takes_its_journal_base;
mod an_edit_the_server_kept_unanswered_settles_below_the_head_while_one_beside_it_waits;
mod an_edit_the_server_kept_without_answering_settles_once_another_device_builds_on_it;
mod an_edit_whose_log_stays_withheld_after_a_lost_revocation_is_set_aside_after_some_drains;
mod an_editor_rotates_a_workspace_a_reader_was_taken_off;
mod an_editor_served_part_of_the_organizations_log_signs_into_it;
mod an_editor_writes_under_a_key_made_by_one_who_is_no_contact;
mod an_entry_appended_offline_with_no_key_here_is_sealed_only_once_its_key_comes;
mod an_entry_signed_with_a_replaced_key_after_its_replacement_answers_replaced;
mod an_entry_the_server_could_not_store_waits_and_is_sent_once;
mod an_entry_the_server_refuses_is_kept_until_it_is_let_go;
mod an_epoch_made_while_a_block_waits_to_be_sent_leaves_it_out;
mod an_escrow_key_a_demoted_administrator_makes_is_refused;
mod an_escrow_key_sealed_as_an_administrator_took_a_new_phrase_opens_with_the_new_one;
mod an_escrow_key_the_server_puts_in_place_is_refused;
mod an_escrow_secret_is_held_apart_from_content_keys;
mod an_escrow_wrap_from_a_revoked_editor_waits_on_a_log_short_of_what_was_kept;
mod an_exported_artifact_imports_pointing_to_its_imported_source;
mod an_exported_log_verifies_elsewhere_against_the_block_it_was_written_in;
mod an_image_round_trips_without_being_re_encoded;
mod an_import_another_device_of_the_account_made_first_stands;
mod an_import_keeps_a_tree_whole_or_not_at_all;
mod an_import_of_many_blocks_lets_others_in_between_its_disk_writes;
mod an_import_the_disk_refuses_sends_nothing;
mod an_import_under_the_id_of_a_block_someone_else_made_is_set_aside;
mod an_imports_signature_is_no_message_its_importer_wrote;
mod an_invitation_is_made_and_opens_where_share_links_are_off_but_the_organization_shares_outside;
mod an_invitation_makes_its_first_opener_a_contact_with_the_access_chosen;
mod an_invitation_whose_contact_link_fails_leaves_no_share_link;
mod an_offer_of_ownership_ends_with_the_access_of_whom_it_was_made_to;
mod an_offline_edit_merges_against_the_head_it_left_after_the_server_pruned_it;
mod an_offline_edit_on_a_head_it_never_held_merges_with_no_base_once_the_server_pruned_it;
mod an_offline_edit_on_a_head_the_device_never_had_is_sealed;
mod an_offline_edit_on_a_head_whose_parts_are_gone_merges_with_no_base;
mod an_offline_edit_on_a_merge_whose_stash_the_server_pruned_reaches_it;
mod an_offline_edit_on_a_rename_the_device_never_had_keeps_the_new_name;
mod an_offline_save_under_a_key_named_between_the_last_lowering_and_the_head_goes_through;
mod an_offline_save_whose_log_read_failed_reads_it_again_before_it_is_sent;
mod an_old_key_the_server_relabels_as_a_new_epoch_opens_nothing;
mod an_older_pin_the_server_sends_again_is_not_taken;
mod an_open_part_writers_chunks_survive_a_collection;
mod an_organization_log_served_for_a_new_phrase_is_refused_unless_its_path_proves_it;
mod an_organization_whose_root_the_server_swaps_is_refused;
mod an_organizations_log_read_again_sends_only_what_was_appended;
mod an_organizations_policies_are_read_by_its_members_and_enforced_by_the_server;
mod an_outbox_entrys_parts_survive_a_collection_until_and_after_it_publishes;
mod an_owner_only_block_is_read_by_its_author_alone;
mod an_owner_only_blocks_keys_are_sealed_to_nobody_key_work_lists;
mod an_owner_restarted_after_it_revokes_a_member_is_withheld_a_log_without_the_revocation;
mod an_owner_s_offline_save_after_its_revocation_s_answer_was_lost_is_never_sent_under_the_old_epoch;
mod an_owner_s_offline_save_after_its_revocation_was_dropped_unanswered_stays_unsent_across_a_restart;
mod an_owner_s_offline_save_while_the_server_withholds_its_revocation_is_kept_and_sent_once_served;
mod an_owner_s_revocation_whose_write_was_lost_is_sent_again_after_a_restart;
mod an_owner_s_revocation_whose_write_was_lost_is_sent_again_by_the_next_read;
mod an_owner_s_revocation_whose_write_was_lost_while_the_log_moved_on_is_told_to_have_not_gone_through;
mod an_owner_s_save_after_it_revokes_a_member_is_sealed_under_a_new_epoch;
mod an_owner_s_save_after_it_revokes_a_member_rotates_though_key_work_lists_no_rotation;
mod an_owner_s_save_after_its_revocation_s_answer_was_lost_reads_the_log_again;
mod an_owner_s_saves_while_the_server_withholds_its_revocation_are_locked_and_mint_nothing;
mod an_owner_whose_refs_refuse_a_cleared_awaited_row_keeps_the_log_unsure_though_a_read_answers;
mod an_owner_whose_refs_refused_its_revocation_s_awaited_row_keeps_the_log_unsure_until_it_is_kept;
mod an_update_waits_longer_after_each_refusal_within_its_bounds;
mod another_blocks_commit_served_as_a_head_is_refused;
mod another_blocks_key_named_as_current_is_refused;
mod commits_made_offline_by_a_fast_clock_are_sent_once_the_device_connects;
mod contacts_keep_sharing_after_one_of_them_takes_a_new_recovery_phrase;
mod contents_read_together_match_what_each_block_saved;
mod damage_to_what_waits_and_to_edits_not_saved_is_listed_once_and_goes_in_one_discard;
mod damaged_edits_are_let_go_of_apart_from_what_was_set_aside;
mod devices_shown_two_logs_find_the_fork_when_they_compare_heads;
mod discarding_a_folder_the_server_never_had_discards_what_was_made_in_it;
mod edits_are_kept_under_an_older_key_while_the_newest_is_not_here;
mod edits_sealed_offline_are_published_when_the_device_reconnects;
mod edits_to_a_block_whose_access_was_lost_wait_aside_until_it_returns;
mod entries_the_server_takes_no_more_of_for_now_are_each_read_a_few_times;
mod every_lowering_awaited_on_a_log_is_awaited_whatever_order_answers_arrive_in;
mod history_is_thinned_but_the_head_and_bookmarks_survive;
mod kept_edits_open_as_they_were_kept;
mod kept_edits_sealed_with_a_key_not_on_the_device_keep_their_origin_until_it_arrives;
mod kept_edits_set_aside_are_bounded_told_once_they_read_and_never_sent;
mod keys_asked_for_as_the_connection_dropped_are_asked_for_again;
mod keys_read_before_a_creation_someone_else_made_is_set_aside_keep_their_root;
mod large_files_saved_at_once_through_a_relay_all_arrive;
mod leaving_a_shared_workspace_leaves_its_rotation_to_who_can_edit_it;
mod making_a_block_whose_log_this_device_holds_keeps_its_root;
mod metadata_is_sealed_on_the_server_and_opened_by_members;
mod metadata_that_does_not_decode_is_an_error_rather_than_blank;
mod moving_a_block_to_the_top_follows_who_may_make_workspaces;
mod notes_made_offline_are_sent_under_the_epoch_there_is;
mod nothing_is_sealed_by_a_log_that_stops_at_a_newer_builds_record;
mod nothing_is_written_of_a_block_whose_kept_head_does_not_read;
mod objects_move_between_devices_and_a_bucket_directly;
mod objects_move_through_the_servers_own_s3_endpoint;
mod of_two_joins_of_one_block_on_their_way_only_the_newer_answers_for_the_session;
mod one_bad_entry_among_good_ones_is_the_only_one_refused;
mod only_what_goes_on_a_refused_edit_is_set_aside_with_it;
mod participants_of_a_session_compare_the_log_heads_they_kept;
mod references_declared_by_content_reach_the_graph;
mod relayed_messages_reach_one_peer_or_all_of_them_sealed;
mod removing_a_member_rotates_a_workspaces_search_index_with_it;
mod removing_a_member_rotates_the_organizations_settings;
mod removing_a_member_shuts_them_out_and_rotates_what_they_could_read;
mod seals_made_offline_the_journal_cannot_start_from_go_without_it;
mod sending_what_waits_reads_each_operation_a_few_times;
mod summaries_naming_a_block_twice_keep_its_newer_head;
mod swapping_ids_replaces_every_written_form_of_each;
mod telling_what_waits_reads_no_more_of_it_however_much_waits;
mod the_account_block_shares_a_bounded_set_of_heads;
mod the_end_of_a_log_is_read_from_the_length_this_device_last_heard;
mod the_first_page_of_a_long_log_costs_that_page_and_log_n_hashes;
mod the_next_editor_seals_once_the_server_writes_a_lost_holders_leave;
mod the_owner_writes_under_a_key_a_share_links_opener_made;
mod the_same_organization_log_listed_as_a_block_and_as_an_organization_is_proven_by_its_head;
mod the_server_naming_itself_in_key_work_is_sealed_nothing;
mod two_awaited_lowerings_are_kept_across_a_restart_and_a_log_holding_one_is_withheld;
mod two_contacts_taking_new_phrases_at_once_still_follow_each_other;
mod two_devices_of_a_new_account_keep_both_its_letters_signing_in_at_once;
mod two_devices_sealing_one_head_keep_only_the_winners_trim;
mod two_lost_revocations_to_one_log_that_go_through_are_told_once;
mod two_peers_of_one_account_read_each_others_blocks;
mod what_a_block_references_is_unknown_while_only_some_of_it_is_known;
mod what_a_policy_governs_waits_while_the_server_cannot_read_it;
mod what_another_scope_on_the_device_names_survives_a_collection;
mod what_changed_of_a_history_let_go_meanwhile_is_never_kept_as_the_whole;
mod what_is_carried_under_a_key_a_removed_member_holds_is_sealed_again;
mod what_is_damaged_and_waits_is_discarded_with_all_that_waits_behind_it;
mod what_is_damaged_of_a_file_set_aside_goes_without_the_file_or_what_is_in_it;
mod what_is_in_a_folder_moved_offline_is_readable_where_it_is_and_nowhere_else;
mod what_is_in_force_at_a_block_not_sent_yet_is_answered_from_this_device;
mod what_is_made_in_a_block_the_server_refused_waits_aside_with_it;
mod what_is_made_where_this_device_never_listed_leaves_the_listing_unknown;
mod what_is_signed_or_named_by_its_hash_hashes_as_it_did_before;
mod what_the_server_refused_of_a_fast_clock_is_sent_once_the_clock_is_right;
mod what_this_device_made_keeps_its_summary_as_the_rest_is_listed_again;
mod what_waits_and_does_not_read_holds_back_its_block_alone;
mod what_waits_in_a_folder_someone_else_made_goes_there_and_outlives_what_was_made_of_it;
mod what_waits_under_a_key_no_log_can_be_read_to_judge_is_not_sent;
mod what_was_changed_after_a_damaged_commit_waits_behind_it;
mod what_was_made_in_a_folder_moved_offline_is_made_in_it_where_it_is;
mod what_was_made_offline_waits_while_a_log_stops_at_a_newer_builds_record;
mod whether_a_blocks_key_is_here_is_not_told_offline;

struct Harness {
    server: Running,
    url: String,
}

impl Harness {
    async fn start() -> Self {
        Self::configured(be_server::ServerConfig::OPEN).await
    }

    async fn configured(config: be_server::ServerConfig) -> Self {
        be_lib_build_id::install("test");
        let server = Running::start(config).await;
        Self {
            url: format!("ws://{}", server.address),
            server,
        }
    }

    async fn owner(&self, email: &str) -> Peer<MemoryStore> {
        Peer::connect(
            PeerConfig::new(
                &self.url,
                identity(email),
                Credentials::Token(self.server.register(email, email).await),
            )
            .chunker(ChunkerConfig::SMALL),
            MemoryStore::new(),
        )
        .await
        .unwrap()
    }

    async fn second(&self, owner: &Peer<MemoryStore>) -> Peer<MemoryStore> {
        self.on_phrase(owner, owner.keys().identity().clone()).await
    }

    /// Another device of `owner`'s account, holding `phrase`.
    async fn on_phrase(
        &self,
        owner: &Peer<MemoryStore>,
        phrase: be_block_keys::RecoverySecret,
    ) -> Peer<MemoryStore> {
        Peer::connect(
            PeerConfig::new(
                &self.url,
                phrase,
                Credentials::Token(owner.token().to_owned()),
            )
            .organization(Some(owner.organization()))
            .chunker(ChunkerConfig::SMALL),
            MemoryStore::new(),
        )
        .await
        .unwrap()
    }

    async fn member(&self, admin: &Peer<MemoryStore>, email: &str) -> Peer<MemoryStore> {
        self.member_pinning(admin, email, admin.keys().escrow())
            .await
    }

    async fn member_pinning(
        &self,
        admin: &Peer<MemoryStore>,
        email: &str,
        escrow: Option<be_block_protocol::EscrowKey>,
    ) -> Peer<MemoryStore> {
        let own = self.owner(email).await;
        let card = crate::contacts::card(
            admin.account(),
            admin.keys().identity(),
            "Admin",
            "admin@example.com",
        );
        let code = crate::contacts::invite(
            &admin.connection(),
            admin.keys().identity(),
            &card,
            admin.organization(),
            &crate::contacts::Pinned {
                root: admin.keys().organization_root(),
                escrow,
                ..crate::contacts::Pinned::default()
            },
            &admin.checked_organization().await.unwrap().unwrap(),
        )
        .await
        .unwrap();
        let theirs = crate::contacts::card(own.account(), own.keys().identity(), email, email);
        crate::contacts::accept_link(
            &own.connection(),
            own.keys().identity(),
            &theirs,
            &code,
            crate::contacts::Expected::Invitation,
            &Default::default(),
        )
        .await
        .unwrap();
        admin.finish_links().await.unwrap();
        admin.refresh_contacts().await.unwrap();
        Peer::connect(
            PeerConfig::new(
                &self.url,
                own.keys().identity().clone(),
                Credentials::Token(own.token().to_owned()),
            )
            .organization(Some(admin.organization()))
            .chunker(ChunkerConfig::SMALL),
            MemoryStore::new(),
        )
        .await
        .unwrap()
    }

    fn config(&self, like: &Peer<MemoryStore>, refs: &refs::RefsDb) -> PeerConfig {
        PeerConfig::new(
            &self.url,
            like.keys().identity().clone(),
            Credentials::Token(like.token()),
        )
        .organization(Some(like.organization()))
        .chunker(ChunkerConfig::SMALL)
        .refs(refs.clone())
    }

    async fn device<S: ObjectStore + Clone>(
        &self,
        like: &Peer<MemoryStore>,
        refs: &refs::RefsDb,
        store: &S,
    ) -> Peer<S> {
        Peer::connect(self.config(like, refs), store.clone())
            .await
            .unwrap()
    }

    fn offline<S: ObjectStore + Clone>(
        &self,
        like: &Peer<MemoryStore>,
        refs: &refs::RefsDb,
        store: &S,
    ) -> Peer<S> {
        Peer::cached(self.config(like, refs), like.account(), store.clone()).unwrap()
    }

    /// A new account's connection to `url` (the server, or a relay in front of it), signed in
    /// with its token, keeping time by `clock`.
    async fn connection(&self, url: &str, clock: &Clock) -> std::sync::Arc<Connection> {
        let token = self
            .server
            .register(&format!("{}@example.com", Uuid::new_v4()), "Connection")
            .await;
        Connection::connect(url, clock, &Credentials::Token(token))
            .await
            .expect("the connection opens signed in")
            .0
    }

    async fn reconnect<S: ObjectStore>(&self, peer: &Peer<S>, token: String) {
        self.reconnect_on(peer, token, &Clock::real()).await;
    }

    /// `peer` connected again keeping time by a manual clock, as a test whose writes contend on
    /// purpose wants: an update's backoff then waits for no real time (`Peer::back_off`).
    async fn on_manual_clock(&self, peer: &Peer<MemoryStore>) {
        self.reconnect_on(peer, peer.token(), &Clock::manual())
            .await;
    }

    async fn reconnect_on<S: ObjectStore>(&self, peer: &Peer<S>, token: String, clock: &Clock) {
        let (connection, signed_in) =
            Connection::connect(&self.url, clock, &Credentials::Token(token))
                .await
                .expect("the server signs the device in");
        peer.attach(connection, signed_in.token.0).await.unwrap();
    }

    /// A relay to the server.
    fn relay(&self) -> be_block_fault_relay::Relay {
        let server = self.url.trim_start_matches("ws://").parse();
        be_block_fault_relay::Relay::start(server.expect("the server listens on an address"))
    }

    fn database(&self) -> rusqlite::Connection {
        be_lib_sqlite_schema::open(self.server.directory.join("metadata.sqlite")).unwrap()
    }

    async fn stop(self) {
        self.server.stop().await;
    }
}

/// Whether `events` already holds `Event::KeysChanged`, without waiting: a key that opens here
/// is told before the call that opened it returns (`KeyBook::on_opened`).
fn told_keys_changed(events: &mut tokio::sync::broadcast::Receiver<crate::Event>) -> bool {
    loop {
        match events.try_recv() {
            Ok(crate::Event::KeysChanged) => return true,
            Ok(_) | Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {}
            Err(_) => return false,
        }
    }
}

/// A local account's peer (`Peer::local`), with no server: its history is the one it holds.
fn local_peer_with(
    account: Uuid,
    organization: Uuid,
    refs: &refs::RefsDb,
    store: &MemoryStore,
) -> Peer<MemoryStore> {
    Peer::local(
        PeerConfig::new("", identity("local@example.com"), Credentials::Header)
            .chunker(ChunkerConfig::SMALL)
            .refs(refs.clone()),
        account,
        organization,
        store.clone(),
    )
    .unwrap()
}

fn local_peer_on(store: &MemoryStore) -> Peer<MemoryStore> {
    local_peer_with(
        Uuid::now_v7(),
        Uuid::now_v7(),
        &refs::RefsDb::memory(),
        store,
    )
}

fn local_peer() -> Peer<MemoryStore> {
    local_peer_on(&MemoryStore::new())
}

/// Saves each of `words` into the text `block` in turn, on from `head`: the commits made.
async fn saved_from(
    peer: &Peer<MemoryStore>,
    block: Uuid,
    mut head: Option<be_block_commit::CommitId>,
    words: &[&str],
) -> Vec<be_block_commit::CommitId> {
    let mut commits = Vec::new();
    for word in words {
        let Ok(Saved::Published(commit)) = peer.save(block, &TextBlock::of(*word), head).await
        else {
            panic!("a local commit was not final");
        };
        head = Some(commit);
        commits.push(commit);
    }
    commits
}

/// Saves each of `words` into the new text `block` in turn: the commits made.
async fn saved(
    peer: &Peer<MemoryStore>,
    block: Uuid,
    words: &[&str],
) -> Vec<be_block_commit::CommitId> {
    saved_from(peer, block, None, words).await
}

/// The block's history as `peer` lists it: each commit, and whether it is the head.
async fn listed(peer: &Peer<MemoryStore>, block: Uuid) -> Vec<(be_block_commit::CommitId, bool)> {
    peer.history(block)
        .await
        .unwrap()
        .iter()
        .map(|entry| (entry.commit, entry.head))
        .collect()
}

/// `commits`, oldest first, as `listed` lists them: newest first, with `head` marked.
fn marked(
    commits: &[be_block_commit::CommitId],
    head: be_block_commit::CommitId,
) -> Vec<(be_block_commit::CommitId, bool)> {
    commits
        .iter()
        .rev()
        .map(|commit| (*commit, *commit == head))
        .collect()
}

/// The access log of `block`, in the organization a test's `KeyBook` is of.
pub(crate) fn log_of(block: Uuid) -> be_block_keys::LogId {
    be_block_keys::LogId::Block {
        organization: [0; 16],
        block: block.into_bytes(),
    }
}

/// What the author of an entry of the log of `block`, in `organization`, that says `text` signs.
fn wrote(organization: Uuid, block: Uuid, text: &[u8]) -> be_block_keys::Statement {
    crate::peer::entry_statement(organization, block, Uuid::nil(), Hash::of(text))
}

async fn workspace(peer: &Peer<MemoryStore>, name: &str) -> Uuid {
    peer.create_block(
        Uuid::now_v7(),
        be_type_workspace::WorkspaceContent::CONTENT_TYPE,
        BlockParent::Root,
        &be_block_content::BlockMetadata::named(name),
        false,
    )
    .await
    .unwrap()
    .id
}

async fn my_files(peer: &Peer<MemoryStore>) -> Uuid {
    peer.create_block(
        be_block::my_files(peer.organization(), peer.account()),
        be_type_workspace::WorkspaceContent::CONTENT_TYPE,
        BlockParent::Root,
        &be_block_content::BlockMetadata::named("My files"),
        false,
    )
    .await
    .unwrap()
    .id
}

/// Imports `saved` at the root and uploads it, with every answer `queue_import` and
/// `upload_import` give.
async fn import_one(
    peer: &Peer<MemoryStore>,
    saved: crate::transfer::SavedBlock,
) -> Vec<crate::peer::Imported> {
    let mut answers = Vec::new();
    let queued = peer
        .queue_import(
            &[(saved, BlockParent::Root)],
            |_, imported| answers.push(imported),
            async || {},
        )
        .await;
    peer.upload_import(queued, |_, imported| answers.push(imported))
        .await;
    answers
}

/// A store that counts the objects looked for or read.
#[derive(Clone, Default)]
struct Counting {
    inner: MemoryStore,
    looked: Arc<AtomicUsize>,
}

impl ObjectStore for Counting {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        self.inner.put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        self.looked.fetch_add(1, Ordering::Relaxed);
        self.inner.get(hash)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        self.looked.fetch_add(1, Ordering::Relaxed);
        self.inner.has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.inner.remove(hash)
    }

    fn identity(&self) -> Option<Vec<u8>> {
        self.inner.identity()
    }
}

impl Counting {
    fn looked(&self) -> usize {
        self.looked.load(Ordering::Relaxed)
    }
}

/// A store whose copies of some objects are damaged.
#[derive(Clone)]
struct Damaged {
    store: MemoryStore,
    objects: Vec<Hash>,
}

impl Damaged {
    fn of(store: MemoryStore, objects: impl IntoIterator<Item = Hash>) -> Self {
        let objects = objects.into_iter().collect();
        Self { store, objects }
    }
}

impl ObjectStore for Damaged {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        self.store.put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        let mut bytes = self.store.get(hash)?;
        if self.objects.contains(&hash)
            && let Some(last) = bytes.as_mut().and_then(|bytes| bytes.last_mut())
        {
            *last ^= 1;
        }
        Ok(bytes)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        self.store.has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.store.remove(hash)
    }

    fn identity(&self) -> Option<Vec<u8>> {
        self.store.identity()
    }
}

async fn text<S: ObjectStore>(peer: &Peer<S>, block: Uuid) -> String {
    let opened = peer
        .open::<be_type_text::TextContent>(block)
        .await
        .unwrap()
        .expect("the block has content");
    be_type_text::TextBlock::text(&opened)
}

/// A device on `harness` with the default chunker, so a large text is a few large objects.
async fn device(harness: &Harness, email: &str) -> Peer<MemoryStore> {
    Peer::connect(
        PeerConfig::new(
            &harness.url,
            identity(email),
            Credentials::Token(harness.server.register(email, email).await),
        ),
        MemoryStore::new(),
    )
    .await
    .unwrap()
}

/// Another device of `owner`'s account.
async fn another(harness: &Harness, owner: &Peer<MemoryStore>) -> Peer<MemoryStore> {
    Peer::connect(
        PeerConfig::new(
            &harness.url,
            owner.keys().identity().clone(),
            Credentials::Token(owner.token().to_owned()),
        )
        .organization(Some(owner.organization())),
        MemoryStore::new(),
    )
    .await
    .unwrap()
}

/// A text block in a workspace of its own.
async fn note(owner: &Peer<MemoryStore>) -> Uuid {
    let workspace = owner
        .create_block(
            Uuid::now_v7(),
            be_type_workspace::WorkspaceContent::CONTENT_TYPE,
            BlockParent::Root,
            &be_block_content::BlockMetadata::named("Notes"),
            false,
        )
        .await
        .unwrap()
        .id;
    owner
        .create::<be_type_text::TextContent>(BlockParent::Block(workspace))
        .await
        .unwrap()
}

/// A text too large to travel inside a publish (`CARRIED_BYTES`), so its objects move through
/// URLs. Its letters are random so that it stays so once packed: a text that packs small would
/// travel inside the publish, and nothing would go by the URLs these tests are about.
fn large_text() -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 .";
    let random = pseudorandom(6_400_000, 9);
    let line = |line: &[u8]| {
        let letter = |byte: &u8| char::from(LETTERS[usize::from(byte % 64)]);
        line.iter().map(letter).chain(['\n']).collect::<String>()
    };
    random.chunks(64).map(line).collect()
}

/// Moves `account` from `old` to a new phrase, leaving a key change in each contact's mailbox.
async fn new_phrase(
    connection: &std::sync::Arc<crate::Connection>,
    account: Uuid,
    old: &be_block_keys::RecoverySecret,
) -> be_block_keys::RecoverySecret {
    let fresh = be_block_keys::RecoveryPhrase::generate().secret();
    take_phrase(connection, account, old, &fresh).await;
    fresh
}

/// Moves `account` from `old` to `fresh` as a device does (`contacts::set_recovery_key`).
async fn take_phrase(
    connection: &std::sync::Arc<crate::Connection>,
    account: Uuid,
    old: &be_block_keys::RecoverySecret,
    fresh: &be_block_keys::RecoverySecret,
) {
    crate::contacts::set_recovery_key(
        connection,
        account,
        Some(old),
        fresh,
        &std::collections::HashMap::new(),
    )
    .await
    .expect("a new phrase never waits on a contact's mailbox")
    .expect("the old phrase opens everything it sealed");
}

fn identity(email: &str) -> be_block_keys::RecoverySecret {
    let mut bytes = [7u8; 32];
    for (index, byte) in email.bytes().enumerate() {
        bytes[index % 32] = bytes[index % 32].wrapping_mul(31).wrapping_add(byte);
    }
    be_block_keys::RecoverySecret::from_bytes(bytes)
}

fn image(name: &str, bytes: usize, seed: u64) -> ImageContent {
    ImageContent::new(
        ImageHeader {
            source_name: name.into(),
            media_type: "image/png".into(),
            width: 1920,
            height: 1080,
            ..ImageHeader::default()
        },
        pseudorandom(bytes, seed),
    )
}

fn pseudorandom(length: usize, seed: u64) -> Vec<u8> {
    let mut state = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    (0..length)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            u8::try_from((state >> 33) & 0xff).unwrap()
        })
        .collect()
}

struct Link {
    targets: Vec<Uuid>,
}

impl BlockContent for Link {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x11_11);

    fn encode(&self) -> Vec<u8> {
        self.targets
            .iter()
            .flat_map(|target| target.into_bytes())
            .collect()
    }

    fn decode(bytes: &[u8]) -> Result<Self, ContentError> {
        if !bytes.len().is_multiple_of(16) {
            return Err(ContentError::Malformed("link list"));
        }
        Ok(Self {
            targets: bytes
                .as_chunks::<16>()
                .0
                .iter()
                .map(|chunk| Uuid::from_slice(chunk).expect("sixteen bytes"))
                .collect(),
        })
    }

    fn references(&self) -> Vec<Uuid> {
        self.targets.clone()
    }
}

/// Refs for one account in one organization, kept in `db`: scoping `db` again reads them back as a
/// device does when it starts.
fn scoped(db: &refs::RefsDb) -> refs::Refs {
    db.scope(refs::Scope {
        server: "http://server".to_owned(),
        account: Uuid::from_u128(1),
        organization: Uuid::from_u128(2),
    })
    .unwrap()
}

/// A block's summary as the server would tell it, placed under `parent` as of `changed`.
fn placed(id: u128, parent: BlockParent, changed: u64) -> be_block_protocol::BlockSummary {
    be_block_protocol::BlockSummary {
        id: Uuid::from_u128(id),
        content_type: Uuid::from_u128(0x11_11),
        access: be_block_graph::Access::Manage,
        author: None,
        parent: Some(parent),
        head: None,
        metadata: Vec::new(),
        version: None,
        key: None,
        scope: None,
        changed,
        entry: None,
        held: false,
        unplaced: None,
        opens_inside: false,
        sets_access: false,
        size: 0,
        tree_size: 0,
        owner_only: false,
    }
}

/// The ids a listing answers offline.
fn offline_ids(refs: &refs::Refs, listing: be_block_protocol::Listing) -> Option<Vec<Uuid>> {
    refs.cached_listing(listing)
        .map(|blocks| blocks.iter().map(|summary| summary.id).collect())
}

/// A device's refs database in a file of its own, opened again (`open`) for a restart: what was
/// held in memory, the unnamed parts' notes above all, is then read back from the file.
struct RefsFile(std::path::PathBuf);

impl RefsFile {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4())))
    }

    fn open(&self) -> refs::RefsDb {
        refs::RefsDb::open(&self.0).unwrap()
    }

    /// Has `change` made to the operation of `block` that waits `nth`, of those that name it, as
    /// the file holds it: an enum's one field, the key of its kind first. For a file no device has
    /// open.
    fn change_waiting(&self, block: Uuid, nth: u32, change: impl FnOnce(&mut [u8])) {
        let database = rusqlite::Connection::open(&self.0).unwrap();
        let outbox = refs::Table::Outbox.code();
        let (key, mut value): (Vec<u8>, Vec<u8>) = database
            .query_row(
                "SELECT key, value FROM refs WHERE kind = ?1 AND instr(value, ?2) > 0
                 ORDER BY key LIMIT 1 OFFSET ?3",
                rusqlite::params![outbox, block.as_bytes(), nth],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        // It ends the row, after its length: one byte up to 0xfc, else one that says how many hold
        // it (`be_wasm_schema`).
        let of = value.windows(16).position(|at| at == block.as_bytes());
        let rest = |at: usize| value.len() - at;
        // Before one byte of length may be anything, an id that ends as the longer form starts too.
        let starts = |at: &usize| {
            let (before, length) = (value[at - 3], value[at - 1]);
            let long = usize::from(u16::from_le_bytes([value[at - 2], length]));
            before == 0xfd && long == rest(*at)
                || length <= 0xfc && usize::from(length) == rest(*at)
        };
        let operation = (of.unwrap() + 18..value.len())
            .find(starts)
            .expect("the operation ends its row");
        change(&mut value[operation..]);
        database
            .execute(
                "UPDATE refs SET value = ?2 WHERE kind = ?1 AND key = ?3",
                rusqlite::params![outbox, value, key],
            )
            .unwrap();
    }

    /// Has the operation of `block` that waits `nth` read in no build (`change_waiting`): it ends
    /// before it says it does.
    fn damage_waiting(&self, block: Uuid, nth: u32) {
        self.change_waiting(block, nth, |operation| operation[1..].fill(0xff));
    }
}

impl Drop for RefsFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The build of a block's type the test peers run.
const BUILD: be_lib_parts::Hash = be_lib_parts::Hash::from_bytes([3; 32]);

/// Two notes `peer` saved, each in a workspace of its own: one whose readers are many, say, and
/// one whose readers are few. A server that holds both could serve what was sealed in the open
/// one as the secret one's.
async fn open_and_secret(peer: &Peer<MemoryStore>) -> (Uuid, Uuid) {
    let mut notes = Vec::new();
    for name in ["Shared", "Private"] {
        let note = peer
            .create::<be_type_text::TextContent>(BlockParent::Block(workspace(peer, name).await))
            .await
            .unwrap();
        peer.save(note, &be_type_text::TextBlock::of(name), None)
            .await
            .unwrap();
        notes.push(note);
    }
    (notes[0], notes[1])
}

/// Puts `escrow` in the organization's chain straight into the server's database, as a server
/// that makes one up would.
fn put_escrow(harness: &Harness, organization: Uuid, escrow: &be_block_protocol::EscrowKey) {
    harness
        .database()
        .execute(
            "INSERT INTO keys
                (organization_id, id, block_id, kind, epoch, created, public, maker, signature, head)
             VALUES (?1, ?2, ?1, 'escrow', ?3, 0, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                organization.to_string(),
                escrow.id.to_string(),
                i64::try_from(escrow.epoch).unwrap(),
                escrow.public.to_vec(),
                escrow.maker.to_string(),
                escrow.signature,
                escrow.head.to_vec()
            ],
        )
        .unwrap();
}

/// How many wraps the server holds of `key` sealed to `account`.
fn sealed_to(harness: &Harness, key: Uuid, account: Uuid) -> i64 {
    harness
        .database()
        .query_row(
            "SELECT COUNT(*) FROM wrapped_keys WHERE key_id = ?1 AND wrapped_by = ?2",
            [key.to_string(), format!("account:{account}")],
            |row| row.get(0),
        )
        .unwrap()
}

/// The sender and sealed bytes of the server's wrap of `key` sealed to `account`.
fn wrap_to(harness: &Harness, key: Uuid, account: Uuid) -> (Uuid, Vec<u8>) {
    let (sender, sealed): (String, Vec<u8>) = harness
        .database()
        .query_row(
            "SELECT sender, sealed FROM wrapped_keys WHERE key_id = ?1 AND wrapped_by = ?2",
            [key.to_string(), format!("account:{account}")],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    (sender.parse().unwrap(), sealed)
}

/// Puts `wrap`, a key of `organization` sealed to an account, in the server's database as a
/// server that stores what its sender sends would, whether or not it was granted.
fn plant_wrap(harness: &Harness, organization: Uuid, wrap: &be_block_protocol::WrappedKey) {
    let be_block_protocol::WrappedBy::Account(to) = wrap.wrapped_by else {
        panic!("only a wrap sealed to an account is planted");
    };
    harness
        .database()
        .execute(
            "INSERT OR REPLACE INTO wrapped_keys
                (organization_id, key_id, wrapped_by, sender, sealed, sealed_by, sealed_to)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                organization.to_string(),
                wrap.key.to_string(),
                format!("account:{to}"),
                wrap.sender.to_string(),
                wrap.sealed,
                wrap.sealed_by,
                wrap.sealed_to
            ],
        )
        .unwrap();
}

/// The server's wrap of `key` sealed to `account`, with `key`'s row as `peer` holds it, for a
/// device's `KeyBook::absorb`.
fn served_wrap(
    harness: &Harness,
    peer: &Peer<MemoryStore>,
    key: Uuid,
    account: Uuid,
) -> be_block_protocol::KeySet {
    let (sender, sealed) = wrap_to(harness, key, account);
    be_block_protocol::KeySet {
        keys: vec![peer.keys().row(key).unwrap()],
        wrapped: vec![be_block_protocol::WrappedKey {
            key,
            wrapped_by: be_block_protocol::WrappedBy::Account(account),
            sealed_by: None,
            sealed_to: None,
            sender,
            sealed,
        }],
    }
}

/// The newest entry of an access log, taken out of the server's database as a server that
/// withholds it would (`withhold_newest`), to put back with `Withheld::serve`.
struct Withheld {
    organization: Uuid,
    block: Option<Uuid>,
    position: i64,
    entry: Vec<u8>,
}

/// Takes the newest entry of `block`'s log, or with none the organization's, out of the
/// server's database: what it serves stops before it.
fn withhold_newest(harness: &Harness, organization: Uuid, block: Option<Uuid>) -> Withheld {
    let database = harness.database();
    let (position, entry): (i64, Vec<u8>) = match block {
        Some(block) => database.query_row(
            "SELECT position, entry FROM access_log WHERE organization_id = ?1 AND block_id = ?2
             ORDER BY position DESC LIMIT 1",
            [organization.to_string(), block.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ),
        None => database.query_row(
            "SELECT position, entry FROM organization_log WHERE organization_id = ?1
             ORDER BY position DESC LIMIT 1",
            [organization.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ),
    }
    .unwrap();
    match block {
        Some(block) => database.execute(
            "DELETE FROM access_log WHERE organization_id = ?1 AND block_id = ?2 AND position = ?3",
            rusqlite::params![organization.to_string(), block.to_string(), position],
        ),
        None => database.execute(
            "DELETE FROM organization_log WHERE organization_id = ?1 AND position = ?2",
            rusqlite::params![organization.to_string(), position],
        ),
    }
    .unwrap();
    Withheld {
        organization,
        block,
        position,
        entry,
    }
}

impl Withheld {
    /// The entry as an access log entry, to name its hash.
    fn hash(&self) -> be_block_keys::EntryHash {
        be_block_keys::Entry::decode(&self.entry).unwrap().hash()
    }

    /// Puts the entry back: the server serves the whole log again.
    fn serve(self, harness: &Harness) {
        let database = harness.database();
        match self.block {
            Some(block) => database.execute(
                "INSERT INTO access_log (organization_id, block_id, position, entry)
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![
                    self.organization.to_string(),
                    block.to_string(),
                    self.position,
                    self.entry
                ],
            ),
            None => database.execute(
                "INSERT INTO organization_log (organization_id, position, entry)
                 VALUES (?1, ?2, ?3)",
                rusqlite::params![self.organization.to_string(), self.position, self.entry],
            ),
        }
        .unwrap();
    }
}

/// How `LostRevocation` loses the revocation's answer.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Lose {
    /// The relay cuts the connection.
    Cut,
    /// The write is dropped while its answer waits at the relay (the app quit, the task was
    /// aborted), and the device restarts offline from what it kept, as after the process died.
    Dropped,
    /// The relay holds the write itself, then cuts the connection: the server never takes it.
    RequestCut,
    /// The relay holds the write itself, which is dropped meanwhile, and the device restarts
    /// offline from what it kept: the server never takes it.
    RequestDropped,
}

impl Lose {
    /// Whether the relay holds the write rather than its answer, so the server never takes it.
    fn request(self) -> bool {
        matches!(self, Lose::RequestCut | Lose::RequestDropped)
    }
}

/// An owner's second device connected through a fault relay, keeping its refs, with a team the
/// owner granted `bob` View in and a note in it the device saved once (so it checked and kept
/// the team's log), and the relay; then the device revokes bob, and the relay holds the answer
/// (the server takes it) or the write itself (the server never does, `Lose::request`), so the
/// device never learns whether it landed (`KeyBook::sending`).
struct LostRevocation {
    harness: Harness,
    bob: Peer<MemoryStore>,
    team: Uuid,
    note: Uuid,
    /// The note's head as the device saved it before the revocation.
    before: Option<be_block_commit::CommitId>,
    tablet: Peer<MemoryStore>,
    relay: std::sync::Arc<be_block_fault_relay::Relay>,
    /// The owner's token, to sign the device in again.
    token: String,
    /// How many entries the team's log held before the revocation.
    logged: usize,
    /// The device's refs and store, to restart it from.
    refs: refs::RefsDb,
    store: MemoryStore,
}

impl LostRevocation {
    async fn start() -> Self {
        Self::losing(Lose::Cut).await
    }

    async fn losing(lose: Lose) -> Self {
        // Too much for a test's stack in a debug build.
        Box::pin(Self::losing_after(lose, false)).await
    }

    /// As `losing`, and with `carol_first` the owner granted carol View in the team too, and the
    /// device revoked her, answered, keeping her revocation awaited in its refs; then the refs
    /// refuse awaited rows, so the read the device signs bob's revocation on cannot clear it.
    async fn losing_after(lose: Lose, carol_first: bool) -> Self {
        let harness = Harness::start().await;
        let admin = harness.owner("admin@example.com").await;
        let bob = harness.member(&admin, "bob@example.com").await;
        let carol = match carol_first {
            true => Some(harness.member(&admin, "carol@example.com").await),
            false => None,
        };
        let team = workspace(&admin, "Team").await;
        if let Some(carol) = &carol {
            admin
                .grant(team, carol.account(), Access::View)
                .await
                .unwrap();
        }
        let note = admin
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap();
        admin
            .grant(team, bob.account(), Access::View)
            .await
            .unwrap();
        admin.tend().await.unwrap();
        let relay = std::sync::Arc::new(harness.relay());
        let refs = refs::RefsDb::memory();
        let store = MemoryStore::new();
        let tablet = Peer::connect(
            PeerConfig::new(
                &relay.url(),
                admin.keys().identity().clone(),
                Credentials::Token(admin.token().to_owned()),
            )
            .organization(Some(admin.organization()))
            .refs(refs.clone()),
            store.clone(),
        )
        .await
        .unwrap();
        tablet.refresh_keys(None).await.unwrap();
        let before = tablet
            .save(note, &TextBlock::of("before"), None)
            .await
            .unwrap()
            .published();
        assert_eq!(text(&bob, note).await, "before");
        bob.refresh_keys(None).await.unwrap();
        if let Some(carol) = &carol {
            tablet
                .grant(team, carol.account(), Access::None)
                .await
                .unwrap();
            refs.refuse(refs::Table::Awaited, true);
        }

        let logged = admin.access_log(team).await.unwrap().len();
        // The first write the device sends from here (the revocation) holds every answer after
        // it, so the server takes it and its answer never arrives; or holds it and every request
        // after it, so the server never takes it.
        let watching = std::sync::Arc::downgrade(&relay);
        let fired = std::sync::atomic::AtomicBool::new(false);
        let mut writes = relay.count(move |method, _| {
            let write = method == be_block_protocol::server::__args::SERVER_WRITE
                && !fired.swap(true, std::sync::atomic::Ordering::Relaxed);
            if write && let Some(relay) = watching.upgrade() {
                match lose.request() {
                    true => relay.hold_requests(true),
                    false => relay.hold_answers(true),
                }
            }
            write
        });
        let held = relay.held();
        let lost = async {
            match lose.request() {
                true => {
                    let _ = writes.wait_for(|writes| *writes > 0).await;
                }
                false => relay.held_beyond(held).await,
            }
        };
        let tablet = match lose {
            Lose::Cut | Lose::RequestCut => {
                let (revoked, ()) =
                    tokio::join!(tablet.grant(team, bob.account(), Access::None), async {
                        lost.await;
                        relay.cut();
                    });
                assert!(revoked.is_err(), "the revocation's answer never arrived");
                tablet
            }
            Lose::Dropped | Lose::RequestDropped => {
                tokio::select! {
                    _ = tablet.grant(team, bob.account(), Access::None) => {
                        panic!("the revocation's answer arrived")
                    }
                    () = lost => {}
                }
                // Its refs are kept by the server it signed in to: the relay's address.
                let config = PeerConfig {
                    url: relay.url(),
                    ..harness.config(&tablet, &refs)
                };
                let account = tablet.account();
                drop(tablet);
                relay.cut();
                Peer::cached(config, account, store.clone()).unwrap()
            }
        };
        relay.hold_answers(false);
        relay.hold_requests(false);
        assert_eq!(
            admin.access_log(team).await.unwrap().len(),
            logged + usize::from(!lose.request()),
            "the server took the revocation only when its answer was what was lost"
        );
        let token = admin.token();
        drop(admin);
        Self {
            token,
            logged,
            refs,
            store,
            harness,
            bob,
            team,
            note,
            before,
            tablet,
            relay,
        }
    }

    /// The device connected again, straight to the server.
    async fn reconnect(&self) {
        self.harness
            .reconnect(&self.tablet, self.token.clone())
            .await;
    }

    /// The device connected again through the relay, which can count what it sends.
    async fn reconnect_through_relay(&self) {
        let (connection, signed_in) = Connection::connect(
            &self.relay.url(),
            &Clock::real(),
            &Credentials::Token(self.token.clone()),
        )
        .await
        .expect("the server signs the device in");
        self.tablet
            .attach(connection, signed_in.token.0)
            .await
            .unwrap();
    }

    /// The device restarted offline from what it kept, beside it, as after the app quit.
    fn restarted(&self) -> Peer<MemoryStore> {
        let config = PeerConfig {
            url: self.relay.url(),
            ..self.harness.config(&self.tablet, &self.refs)
        };
        Peer::cached(config, self.tablet.account(), self.store.clone()).unwrap()
    }

    /// How many entries the team's log holds now, as another device of the owner reads it.
    async fn logged_now(&self) -> usize {
        self.harness
            .second(&self.tablet)
            .await
            .access_log(self.team)
            .await
            .unwrap()
            .len()
    }

    /// Whether bob, revoked, holds the key the device's head of the note is sealed under.
    async fn bob_holds_the_head_s_key(&self) -> bool {
        let head = self.tablet.local_head(self.note).unwrap();
        let key = self
            .tablet
            .commits()
            .vault()
            .sealed_under(head.hash())
            .unwrap();
        self.bob.refresh_keys(None).await.unwrap();
        self.bob.keys().has(key)
    }

    async fn stop(self) {
        drop(self.relay);
        self.harness.stop().await;
    }
}

/// A workspace `owner` shares with `member` to edit, and what a device of `member`'s kept of it
/// before it went offline.
struct Away {
    harness: Harness,
    owner: Peer<MemoryStore>,
    member: Peer<MemoryStore>,
    team: Uuid,
    refs: refs::RefsDb,
    store: MemoryStore,
}

impl Away {
    async fn start() -> Self {
        let harness = Harness::start().await;
        let owner = harness.owner("owner@example.com").await;
        let member = harness.member(&owner, "member@example.com").await;
        let team = workspace(&owner, "Team").await;
        let public = owner.verified_identity(member.account()).unwrap();
        owner
            .share(team, member.account(), Access::Edit, &public)
            .await
            .unwrap();
        let away = Self {
            harness,
            owner,
            member,
            team,
            refs: refs::RefsDb::memory(),
            store: MemoryStore::new(),
        };
        let laptop = away
            .harness
            .device(&away.member, &away.refs, &away.store)
            .await;
        laptop.summary(team).await.unwrap();
        laptop.refresh_keys(None).await.unwrap();
        away
    }

    /// The device, started offline.
    fn device(&self) -> Peer<MemoryStore> {
        self.harness.offline(&self.member, &self.refs, &self.store)
    }

    async fn back(&self, device: &Peer<MemoryStore>) {
        self.harness.reconnect(device, self.member.token()).await;
    }

    async fn grant(&self, access: Access) {
        self.owner
            .grant(self.team, self.member.account(), access)
            .await
            .unwrap();
    }

    /// Takes the member's access away and gives it back, which outdates the workspace's epoch.
    async fn outdate(&self) {
        self.grant(Access::View).await;
        self.grant(Access::Edit).await;
    }
}

/// A block named `name` made on `device`, which is offline.
async fn made_offline<C: BlockContent>(
    device: &Peer<MemoryStore>,
    name: &str,
    parent: Uuid,
) -> Uuid {
    device
        .keep_creation(
            Uuid::now_v7(),
            C::CONTENT_TYPE,
            BlockParent::Block(parent),
            &BlockMetadata::named(name),
            false,
        )
        .await
        .unwrap()
        .id
}

/// Discards what `peer` lists as not sent of `block` for what it is listed for, or as damaged where
/// it is not listed: the blocks anything went of.
fn discard_listed<S: ObjectStore>(peer: &Peer<S>, block: Uuid) -> Vec<Uuid> {
    let mut listed = peer.unsent().into_iter();
    let listed = listed.find(|unsent| unsent.block == block);
    let shown = listed.map_or(Some(crate::Unsendable::Damaged), |unsent| unsent.refused);
    let gone = peer.discard_unsent(block, shown).unwrap().into_iter();
    gone.map(|(block, _)| block).collect()
}

/// A note named `text` that says so, made on `device`, which is offline.
async fn note_offline(device: &Peer<MemoryStore>, text: &str, parent: Uuid) -> Uuid {
    let note = made_offline::<TextContent>(device, text, parent).await;
    let kept = device.save(note, &TextBlock::of(text), None).await;
    assert!(matches!(kept, Ok(Saved::Kept(_))), "{kept:?}");
    note
}

/// Has `device` give `away`'s workspace the new epoch it is due, by making a block in it.
async fn renew(away: &Away, device: &Peer<MemoryStore>) {
    let before = epochs(device, away.team);
    device
        .create::<TextContent>(BlockParent::Block(away.team))
        .await
        .expect("the workspace gets a new epoch, and a block is made in it");
    assert!(epochs(device, away.team) > before, "no epoch was made");
}

/// Checks that the name and content the server has of `block` are sealed under its newest key,
/// one of the newest epoch of `away`'s workspace.
async fn served_under_current_keys(away: &Away, block: Uuid) {
    let reader = away
        .harness
        .device(&away.owner, &refs::RefsDb::memory(), &MemoryStore::new())
        .await;
    reader.refresh_keys(None).await.unwrap();
    let served = reader.summary(block).await.unwrap();
    let key = served.key.expect("the server names its key");
    assert!(
        !reader.key_outdated(block, key).await.unwrap(),
        "its key is of an outdated epoch"
    );
    assert_eq!(
        be_block_store::sealed_key(&served.metadata).unwrap(),
        key,
        "its name is sealed under another key"
    );
    if let Some(head) = served.head {
        reader.fetch_history(head).await.unwrap();
        assert_eq!(
            reader.commits().vault().sealed_under(head.hash()).unwrap(),
            key,
            "its content is sealed under another key"
        );
    }
}

/// How many epochs `device` holds of `block`'s scope.
fn epochs(device: &Peer<MemoryStore>, block: Uuid) -> usize {
    device.keys().keys_of(block, KeyKind::Scope).len()
}

/// A second device of `like`, connected through a fault relay in front of the server, with its
/// keys refreshed, and the relay.
async fn relayed_device(
    harness: &Harness,
    like: &Peer<MemoryStore>,
) -> (
    std::sync::Arc<be_block_fault_relay::Relay>,
    Peer<MemoryStore>,
) {
    let relay = std::sync::Arc::new(harness.relay());
    let device = Peer::connect(
        PeerConfig::new(
            &relay.url(),
            like.keys().identity().clone(),
            Credentials::Token(like.token()),
        )
        .organization(Some(like.organization()))
        .chunker(ChunkerConfig::SMALL),
        MemoryStore::new(),
    )
    .await
    .unwrap();
    device.refresh_keys(None).await.unwrap();
    (relay, device)
}

/// Runs `sending`, on a device connected through `relay`, holding back the first write it sends
/// and every request after, then cutting the connection: the server never takes the write, and
/// the device never learns whether it landed. Answers what `sending` answered.
async fn lose_first_write<T>(
    relay: &std::sync::Arc<be_block_fault_relay::Relay>,
    sending: impl std::future::Future<Output = T>,
) -> T {
    lose_write(relay, |_| true, sending).await
}

/// As `lose_first_write`, holding back the first write whose ops `matching` picks.
async fn lose_write<T>(
    relay: &std::sync::Arc<be_block_fault_relay::Relay>,
    matching: impl Fn(&[be_block_protocol::Op]) -> bool + Send + 'static,
    sending: impl std::future::Future<Output = T>,
) -> T {
    let watching = std::sync::Arc::downgrade(relay);
    let fired = std::sync::atomic::AtomicBool::new(false);
    let mut writes = relay.count(move |method, args| {
        let write = method == be_block_protocol::server::__args::SERVER_WRITE
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerWriteArgs>(args)
                .is_some_and(|written| matching(&written.ops))
            && !fired.swap(true, std::sync::atomic::Ordering::Relaxed);
        if write && let Some(relay) = watching.upgrade() {
            relay.hold_requests(true);
        }
        write
    });
    let (sent, ()) = tokio::join!(sending, async {
        let _ = writes.wait_for(|writes| *writes > 0).await;
        relay.cut();
    });
    relay.hold_requests(false);
    sent
}

/// Runs `sending`, on a device connected through `relay`, cutting the connection once the server
/// answered the first write that makes a block, before the device hears it.
async fn lose_answer<T>(
    relay: &Arc<be_block_fault_relay::Relay>,
    sending: impl std::future::Future<Output = T>,
) -> T {
    let answering = Arc::downgrade(relay);
    let mut made = relay.count(move |method, args| {
        let makes = method == be_block_protocol::server::__args::SERVER_WRITE
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerWriteArgs>(args)
                .is_some_and(|written| {
                    written
                        .ops
                        .iter()
                        .any(|op| matches!(op, be_block_protocol::Op::CreateBlock { .. }))
                });
        if makes && let Some(relay) = answering.upgrade() {
            relay.hold_answers(true);
        }
        makes
    });
    let (sent, ()) = tokio::join!(sending, async {
        let _ = made.wait_for(|made| *made > 0).await;
        relay.held_beyond(0).await;
        relay.cut();
    });
    relay.hold_answers(false);
    sent
}

/// `device` connected again through `relay`, signed in as `like`.
async fn reconnect_through(
    relay: &be_block_fault_relay::Relay,
    device: &Peer<MemoryStore>,
    like: &Peer<MemoryStore>,
) {
    let (connection, signed_in) = Connection::connect(
        &relay.url(),
        &Clock::real(),
        &Credentials::Token(like.token()),
    )
    .await
    .expect("the server signs the device in");
    device.attach(connection, signed_in.token.0).await.unwrap();
}

/// Makes `accepter` and `maker` each other's verified contacts, by a contact link `maker` makes.
async fn befriend(maker: &Peer<MemoryStore>, accepter: &Peer<MemoryStore>) {
    let code = crate::contacts::make_link(
        &maker.connection(),
        maker.keys().identity(),
        &crate::contacts::card(
            maker.account(),
            maker.keys().identity(),
            "Maker",
            "maker@example.com",
        ),
    )
    .await
    .unwrap();
    crate::contacts::accept_link(
        &accepter.connection(),
        accepter.keys().identity(),
        &crate::contacts::card(
            accepter.account(),
            accepter.keys().identity(),
            "Accepter",
            "accepter@example.com",
        ),
        &code,
        crate::contacts::Expected::Contact,
        &Default::default(),
    )
    .await
    .unwrap();
    maker.finish_links().await.unwrap();
    maker.refresh_contacts().await.unwrap();
    accepter.refresh_contacts().await.unwrap();
}

/// A team where `bob` viewed and was revoked, and the epoch after: `(admin, carol, bob, team,
/// note, head, old)`, `old` the scope epoch Bob still holds.
struct Revoked {
    admin: Peer<MemoryStore>,
    carol: Peer<MemoryStore>,
    bob: Peer<MemoryStore>,
    team: Uuid,
    note: Uuid,
    head: Option<be_block_commit::CommitId>,
    old: Uuid,
}
async fn revoked(harness: &Harness) -> Revoked {
    revoked_from(harness, Access::View).await
}
/// `revoked`, with Bob granted `access` before his revocation.
async fn revoked_from(harness: &Harness, access: Access) -> Revoked {
    let admin = harness.owner("admin@example.com").await;
    let carol = harness.member(&admin, "carol@example.com").await;
    let bob = harness.member(&admin, "bob@example.com").await;
    let team = workspace(&admin, "Team").await;
    let note = admin
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let head = admin
        .save(note, &TextBlock::of("before"), None)
        .await
        .unwrap()
        .published();
    admin
        .grant(team, carol.account(), Access::Edit)
        .await
        .unwrap();
    admin.grant(team, bob.account(), access).await.unwrap();
    admin.tend().await.unwrap();
    bob.refresh_keys(None).await.unwrap();
    let old = bob.keys().scope_key(team).unwrap();
    admin
        .grant(team, bob.account(), Access::None)
        .await
        .unwrap();
    admin.tend().await.unwrap();
    Revoked {
        admin,
        carol,
        bob,
        team,
        note,
        head,
        old,
    }
}
/// Bob, with the server, makes up a data key of the note naming `named`, wraps it under the
/// epoch he still holds and has it listed as the note's newest.
fn plant(harness: &Harness, revoked: &Revoked, named: Option<EntryHash>) -> Uuid {
    let made_up = Uuid::new_v4();
    let carried = CarriedKey {
        key: [5; 32],
        label: planted(made_up, "data", 90),
        block: revoked.note.into_bytes(),
        root: None,
        heads: Heads {
            block: named,
            organization: None,
        },
    };
    let sealed = revoked
        .bob
        .keys()
        .ring()
        .seal(revoked.old, &carried.encode())
        .unwrap();
    let organization = revoked.admin.organization();
    let database = harness.database();
    database
        .execute(
            "INSERT INTO keys (organization_id, id, block_id, kind, epoch, created)
             VALUES (?1, ?2, ?3, 'data', 90, 0)",
            rusqlite::params![
                organization.to_string(),
                made_up.to_string(),
                revoked.note.to_string()
            ],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO wrapped_keys (organization_id, key_id, wrapped_by, sender, sealed)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                organization.to_string(),
                made_up.to_string(),
                revoked.old.to_string(),
                revoked.bob.account().to_string(),
                sealed
            ],
        )
        .unwrap();
    made_up
}
/// Saves as `device`, which opened `made_up`, and checks the save gave the team a new epoch
/// first and wrote under a key Bob never gets.
async fn saves_past(revoked: &Revoked, device: &Peer<MemoryStore>, made_up: Uuid) {
    assert!(
        device.keys().trusted(made_up),
        "the made-up key did not open, so the test shows nothing"
    );
    let epochs = device.keys().keys_of(revoked.team, KeyKind::Scope).len();
    device
        .save(revoked.note, &TextBlock::of("after"), revoked.head)
        .await
        .unwrap();
    assert_eq!(
        device.keys().keys_of(revoked.team, KeyKind::Scope).len(),
        epochs + 1,
        "the save wrote under the made-up key"
    );
    let written = device
        .keys()
        .keys_of(revoked.note, KeyKind::Data)
        .last()
        .unwrap()
        .id;
    assert_ne!(written, made_up);
    revoked.bob.refresh_keys(None).await.unwrap();
    assert!(!revoked.bob.keys().has(written));
}
/// The label a key a test plants carries: its id, `kind` as the server's database spells it,
/// and `epoch`, matching the row the test puts beside it.
pub(crate) fn planted(id: Uuid, kind: &str, epoch: u64) -> be_block_keys::Label {
    be_block_keys::Label {
        id: id.into_bytes(),
        kind: match kind {
            "data" => be_block_keys::KeyRole::Data,
            "scope" => be_block_keys::KeyRole::Scope,
            "escrow" => be_block_keys::KeyRole::Escrow,
            other => panic!("no key kind {other}"),
        },
        epoch,
    }
}

/// Puts a key of `block` with id `key` and `kind`, sealed by Bob as `sealed`, in the server's
/// database, wrapped by `wrapped_by` (an account or a key, as the server writes it).
fn plant_sealed(
    harness: &Harness,
    revoked: &Revoked,
    key: Uuid,
    block: Uuid,
    kind: &str,
    wrapped_by: String,
    sealed: Vec<u8>,
) {
    let organization = revoked.admin.organization();
    let database = harness.database();
    database
        .execute(
            "INSERT INTO keys (organization_id, id, block_id, kind, epoch, created)
             VALUES (?1, ?2, ?3, ?4, 90, 0)",
            rusqlite::params![
                organization.to_string(),
                key.to_string(),
                block.to_string(),
                kind
            ],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO wrapped_keys (organization_id, key_id, wrapped_by, sender, sealed)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                organization.to_string(),
                key.to_string(),
                wrapped_by,
                revoked.bob.account().to_string(),
                sealed
            ],
        )
        .unwrap();
}
/// The head of the team's log, past Bob's revocation, as `device` checks it.
async fn team_head(revoked: &Revoked, device: &Peer<MemoryStore>) -> EntryHash {
    device.checked_access(revoked.team).await.unwrap().1.head
}

/// Hands `block`'s order the `counter`-th submission of one origin, online, and waits for the
/// server to number it.
async fn submitted(peer: &Peer<MemoryStore>, block: Uuid, counter: u64) {
    let submission = be_block_session::Submission {
        id: be_block_session::OpId { origin: 1, counter },
        base: counter - 1,
        barrier: false,
        payload: format!("edit {counter}").into_bytes(),
    };
    let Ok(peer::Submitted::Server(answer)) = peer.submit(block, BUILD, submission, true).await
    else {
        panic!("an online submission goes to the server");
    };
    answer.await.unwrap();
}

/// A seal of a block's session: `content` on `expected`, holding the order through
/// `through`, in the run the order of a block starts in on `peer`'s server.
fn sealing<'a, C: BlockContent>(
    peer: &Peer<MemoryStore>,
    content: &'a C,
    expected: be_block_commit::CommitId,
    through: u64,
) -> Write<'a> {
    Write::encoded(C::CONTENT_TYPE, content.parts(), Some(expected)).seals_journal(Some(
        SealsJournal {
            commit: None,
            tag: BUILD,
            run: peer.first_run(),
            through,
            state: format!("state through {through}").into_bytes(),
            parts: Vec::new(),
        },
    ))
}

/// The server's journal of `block` as `peer` reads it: its base's commit and sequence, and the
/// sequence of each entry after it; none when it holds no entries.
async fn server_journal(
    peer: &Peer<MemoryStore>,
    block: Uuid,
) -> Option<(Option<be_block_commit::CommitId>, u64, Vec<u64>)> {
    let read = peer.read_contents(&[(block, None)]).await.unwrap();
    let journal = read
        .into_iter()
        .next()
        .and_then(|read| read.journal.unwrap())?;
    Some((
        journal.base.commit,
        journal.base.sequence,
        journal.entries.iter().map(|entry| entry.sequence).collect(),
    ))
}

/// Lowering `account` outdates the block's key, and raising it again leaves whoever writes first
/// to make the next, which `maker` does here.
async fn makes_the_next_key(
    owner: &Peer<MemoryStore>,
    (account, identity): (Uuid, &PublicIdentity),
    maker: &Peer<MemoryStore>,
    block: Uuid,
) {
    for access in [Access::View, Access::Edit] {
        owner.share(block, account, access, identity).await.unwrap();
    }
    maker.access_log(block).await.unwrap();
    let old = maker.keys().scope_key(block);
    relayed(maker, block).await.unwrap();
    assert_ne!(maker.keys().scope_key(block), old, "it made the next key");
}
async fn relayed(peer: &Peer<MemoryStore>, block: Uuid) -> Result<(), ClientError> {
    peer.summary(block).await.unwrap();
    peer.relay(block, None, b"typed").await.map(|_| ())
}

/// The accounts, block and key a `JudgedKey` is of.
const VICTIM: Uuid = Uuid::from_u128(1);
const SENDER: Uuid = Uuid::from_u128(2);
const OWNER: Uuid = Uuid::from_u128(3);
const OTHER: Uuid = Uuid::from_u128(4);
const BLOCK: Uuid = Uuid::from_u128(5);
const KEY: Uuid = Uuid::from_u128(6);

/// Edits of one block's log and a key of it that one account seals to another, `VICTIM`, whose
/// device judges it.
struct JudgedKey {
    owner: RecoverySecret,
    victim: RecoverySecret,
    sender: RecoverySecret,
    log: Vec<Step>,
}

impl JudgedKey {
    /// The owner's log, granting the victim and the sender Edit.
    fn new() -> Self {
        let owner = RecoveryPhrase::generate().secret();
        let root = Entry::root(&owner, OWNER.into_bytes(), log_of(BLOCK));
        let mut case = Self {
            owner,
            victim: RecoveryPhrase::generate().secret(),
            sender: RecoveryPhrase::generate().secret(),
            log: vec![root.into()],
        };
        case.grant(VICTIM, case.victim.identity(), Level::Edit);
        case.grant(SENDER, case.sender.identity(), Level::Edit);
        case
    }

    fn root(&self) -> EntryHash {
        self.log[0].hash()
    }

    fn check(&self, steps: &[Step]) -> be_block_keys::Checked {
        be_block_keys::check_log(log_of(BLOCK), self.root(), steps, &|_| None).unwrap()
    }

    fn grant(&mut self, grantee: Uuid, identity: PublicIdentity, level: Level) {
        let record = Record::Grant(Grant {
            grantee: grantee.into_bytes(),
            identity,
            level,
            authority: Authority::Log,
        });
        let checked = self.check(&self.log);
        let next = checked.next(&self.owner, OWNER.into_bytes(), log_of(BLOCK), record);
        self.log.push(next.unwrap().into());
    }

    /// The log goes on with `account` taking a new phrase, `old` its secret until now.
    fn retire(&mut self, account: Uuid, old: &RecoverySecret) -> RecoverySecret {
        let new = RecoveryPhrase::generate().secret();
        let (account, log) = (account.into_bytes(), log_of(BLOCK));
        let entry = Entry::retirement(old, &new, account, log, self.head(), false);
        self.log.push(entry.into());
        new
    }

    fn lower_sender(&mut self, level: Level) {
        self.grant(SENDER, self.sender.identity(), level);
    }

    /// The log as a server serves it that shows entry `at` reduced to what chains it.
    fn reduced(&self, at: usize) -> Vec<Step> {
        let mut log = self.log.clone();
        log[at] = Step::Reduced(log[at].entry().unwrap().reduced());
        log
    }

    fn head(&self) -> EntryHash {
        self.log.last().unwrap().hash()
    }

    /// The victim's device, which pinned the log's root.
    fn device(&self) -> crate::KeyBook {
        let book = self.unpinned();
        book.pin_root(BLOCK, self.root());
        book
    }

    fn unpinned(&self) -> crate::KeyBook {
        crate::KeyBook::new(
            VICTIM,
            Uuid::from_u128(7),
            self.victim.clone(),
            Keyring::new(),
        )
    }

    fn read(&self, book: &crate::KeyBook, log: &[Step]) {
        book.note_log(BLOCK, &self.check(log), log, book.marks());
        book.absorb(KeySet::default());
    }

    /// `KEY`, which is `secret`, sealed by `sender` with `by` to the victim, naming `head`.
    fn sealed(&self, from: (Uuid, &RecoverySecret), secret: u8, head: EntryHash) -> KeySet {
        let to = Party {
            account: VICTIM.into_bytes(),
            public: self.victim.public(),
        };
        self.wrapped(from, (WrappedBy::Account(VICTIM), to), secret, head)
    }

    fn wrapped(
        &self,
        (sender, by): (Uuid, &RecoverySecret),
        (wrapped_by, to): (WrappedBy, Party),
        secret: u8,
        head: EntryHash,
    ) -> KeySet {
        let row = KeyRow {
            id: KEY,
            block: BLOCK,
            kind: KeyKind::Scope,
            epoch: 2,
        };
        let carried = CarriedKey {
            key: [secret; 32],
            label: planted(KEY, "scope", 2),
            block: BLOCK.into_bytes(),
            root: Some(self.root()),
            heads: Heads {
                block: Some(head),
                organization: None,
            },
        };
        let sealed = by.seal_for(sender.into_bytes(), &to, KEY.as_bytes(), &carried.encode());
        KeySet {
            keys: vec![row],
            wrapped: vec![WrappedKey {
                key: KEY,
                wrapped_by,
                sealed_by: None,
                sealed_to: None,
                sender,
                sealed: sealed.unwrap(),
            }],
        }
    }

    fn from_sender(&self, head: EntryHash) -> KeySet {
        self.sealed((SENDER, &self.sender), 7, head)
    }
}
