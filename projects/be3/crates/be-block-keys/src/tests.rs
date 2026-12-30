use super::*;
use crate::noise::{Initiator, Responder, hosted_prologue};
use crate::signed::SignedBytes;
use sha2::Digest;

mod a_ban_checks_only_from_an_editor_and_only_a_grant_lifts_it;
mod a_block_is_above_another_only_as_signed_parent_records_place_it;
mod a_block_path_hides_another_readers_retirement;
mod a_bogus_answer_does_not_end_a_pairing;
mod a_cache_holds_no_more_than_its_weight_and_lets_go_of_the_oldest;
mod a_contact_card_opens_only_with_its_code_in_its_role;
mod a_contact_verifies_what_another_signed_with_the_key_on_its_card;
mod a_derived_nonce_is_what_it_was_before;
mod a_grant_or_administrator_checks_only_as_one_who_may_make_it_signed_it;
mod a_hosted_handshake_opens_only_between_the_keys_it_names;
mod a_join_link_grants_join_and_its_grant_fixes_the_chain_before_it;
mod a_kept_log_checks_only_what_was_appended_and_refuses_a_rewritten_prefix;
mod a_key_change_carries_the_new_signing_key;
mod a_log_checked_on_from_any_entry_is_the_log_checked_whole;
mod a_log_stops_at_an_entry_only_a_newer_build_knows;
mod a_log_tells_each_level_as_of_each_of_its_entries;
mod a_low_order_public_key_is_sealed_nothing_and_opens_nothing;
mod a_member_is_signed_in_by_an_invitation_and_an_agent_by_its_maker;
mod a_pairing_message_travels_in_the_one_format;
mod a_path_keeps_whole_only_the_invitations_its_members_came_by;
mod a_path_that_reduces_an_administrator_record_is_refused;
mod a_proof_path_proves_one_right_and_still_tells_what_lowered_anyone;
mod a_record_below_naming_a_head_before_its_signers_revocation_checks_only_where_the_revocation_commits_to_it;
mod a_record_that_lowers_an_account_gives_the_log_no_key_of_it;
mod a_recovery_phrase_round_trips_through_its_words;
mod a_retired_key_signs_nothing_after_its_retirement;
mod a_retired_keys_record_below_naming_a_head_before_the_retirement_is_refused;
mod a_seal_made_by_its_recipient_opens_as_from_its_sender;
mod a_seal_of_another_scheme_does_not_open;
mod a_sealed_key_opens_only_from_the_account_that_sealed_it;
mod a_share_link_grants_whoever_opens_it_until_it_is_revoked;
mod a_signature_over_one_statement_is_none_over_another;
mod a_statement_its_verifier_makes_again_is_the_bytes_it_was_before;
mod a_typed_code_is_normalized;
mod an_access_root_checks_only_as_its_creator_signed_it;
mod an_administrators_demotion_commits_to_a_chain_several_levels_below;
mod an_endorsement_with_a_field_only_a_newer_build_knows_still_stands;
mod an_entry_whose_outline_its_record_belies_is_refused;
mod an_entry_with_a_field_only_a_newer_build_knows_checks_as_it_was_signed;
mod an_escrow_key_signs_the_next_and_opens_what_is_sealed_to_it;
mod an_invite_code_opens_only_its_own_organizations_key;
mod an_offer_ends_with_its_accounts_access_and_follows_its_keys;
mod an_opening_checks_only_as_a_manager_signed_it;
mod an_owner_record_checks_only_as_the_owner_signed_it_and_a_path_cannot_hide_one;
mod any_range_and_any_newer_head_of_a_merkle_tree_verify_with_log_n_hashes;
mod authority_from_a_path_that_hides_a_lowering_is_refused;
mod authority_from_a_path_that_hides_a_retirement_is_refused;
mod authority_from_an_organization_path_that_hides_an_administrators_retirement_is_refused;
mod authority_from_another_log_is_checked_once_as_of_each_head;
mod authority_from_far_above_is_checked_once_per_log;
mod pairing_with_a_different_code_fails;
mod pairing_with_the_same_code_shares_a_key;
mod the_empty_tree_is_a_prefix_only_under_its_own_root;
mod the_hosted_handshake_makes_noises_published_ik_vector;
mod the_words_of_a_phrase_are_what_they_were_before;
mod what_a_code_makes_is_what_it_was_before;
mod what_a_phrase_makes_is_what_it_was_before;
mod what_an_account_seals_for_itself_opens_only_with_its_secret;
mod what_is_hashed_is_what_it_was_before;

/// The organization the blocks of these tests are in.
const ORGANIZATION: [u8; 16] = [77; 16];

/// The log of `block`.
fn log_of(block: [u8; 16]) -> LogId {
    LogId::Block {
        organization: ORGANIZATION,
        block,
    }
}

/// `entry` saying what `change` makes of it, under the signature it had.
fn claimed(entry: &Entry, change: impl FnOnce(&mut AccessEntry)) -> Entry {
    let mut says = AccessEntry::clone(entry);
    change(&mut says);
    let mut signed: SignedBytes = be_wasm_schema::decode(&entry.encode()).unwrap();
    signed.bytes = be_wasm_schema::encode(&Statement::Access(says)).unwrap();
    Entry::decode(&signed.encode()).unwrap()
}

/// The signatures `run` verifies.
fn verified(run: impl FnOnce()) -> usize {
    let before = signatures_verified();
    run();
    (signatures_verified() - before) as usize
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}
fn key(text: &str) -> [u8; 32] {
    hex(text).try_into().unwrap()
}

/// A phrase whose entropy is 0x7f throughout, as one of BIP 39's test vectors has it.
fn phrase() -> RecoveryPhrase {
    let words = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    RecoveryPhrase::parse(words).unwrap()
}
