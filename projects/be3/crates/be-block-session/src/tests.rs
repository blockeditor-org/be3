use super::*;

mod a_run_after_a_stop_numbers_edits_above_any_lost;
mod everyone_in_a_session_has_a_seat_of_their_own_until_they_leave;
mod replicas_fed_one_order_agree_on_the_holder_at_every_number;
mod the_first_participant_names_the_build_the_session_speaks;
mod the_holder_is_the_last_claimant_with_edit_access_else_the_first_editor;
mod the_order_numbers_each_submission_and_carries_its_floor;

const TAG: be_lib_parts::Hash = be_lib_parts::Hash::from_bytes([7; 32]);

fn joined(may_edit: bool, tag: be_lib_parts::Hash) -> be_block_protocol::MembershipChange {
    be_block_protocol::MembershipChange::Joined(be_block_protocol::JoinedParticipant {
        tag,
        may_edit,
    })
}
