use super::*;

/// The server says this account may not edit the block as an edit is made ready to send (its key
/// is asked for, say). The replica gives the edit up, as when the edit itself is refused so, and
/// the next one, made once the account may edit, does not wait behind it.
#[test]
fn an_edit_refused_before_it_was_sent_as_this_account_may_not_edit_is_given_up() {
    with_test_types_on(
        be_block_client::Clock::manual(),
        |peer, shared, mut replicas| async move {
            let refusal = ClientError::Refused(
                be_block_protocol::ErrorCode::PermissionDenied,
                "not editable".into(),
            );
            let block =
                edit_that_failed_before_it_was_sent(&peer, &shared, &mut replicas, refusal).await;
            add_to_counter(&mut replicas, block, 7, 10);
            journaled_counting(&peer, &shared, &mut replicas, block, 10).await;
            assert_eq!(heard_entries_of(&peer, block), 1);
        },
    );
}
