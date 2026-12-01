use super::*;

/// An owner's device revokes a reader, and the write is lost before the server takes it.
/// Meanwhile another device of the owner changes the team's log, so the revocation no longer
/// follows it. The device's next read finds it missing and sends nothing, not even to have the
/// server refuse it: it is told as a
/// lowering that did not go through (`Peer::take_lowerings`), for the host to tell the person,
/// and the log is judged as served from then on.
#[tokio::test]
async fn an_owner_s_revocation_whose_write_was_lost_while_the_log_moved_on_is_told_to_have_not_gone_through()
 {
    let lost = LostRevocation::losing(Lose::RequestCut).await;
    let other = lost.harness.second(&lost.tablet).await;
    other
        .grant(lost.team, lost.bob.account(), Access::Edit)
        .await
        .unwrap();
    let writes = lost
        .relay
        .count(|method, args| {
            method == be_block_protocol::__args::SERVER_WRITE
                && be_wasm_ops::decode::<be_block_protocol::__args::ServerWriteArgs>(args)
                    .is_some_and(|written| {
                        written
                            .ops
                            .iter()
                            .any(|op| {
                                matches!(
                                    op,
                                    be_block_protocol::Op::AppendLog(
                                        be_block_protocol::LogRecord::Grant {
                                            access: Access::None,
                                            ..
                                        }
                                    )
                                )
                            })
                    })
        });
    lost.reconnect_through_relay().await;
    lost.tablet.checked_access(lost.team).await.unwrap();
    assert_eq!(
        *writes.borrow(),
        0,
        "a revocation that no longer follows the log was sent again"
    );
    assert_eq!(
        lost.tablet.take_lowerings(),
        [crate::Lowering::DidNotGoThrough(lost.team)],
        "a revocation that can no longer land was not told"
    );
    assert!(lost.tablet.keys().is_unsure(lost.team).is_none());
    assert_eq!(
        lost.logged_now().await,
        lost.logged + 1,
        "only the other device's grant is in the log"
    );
    lost.stop().await;
}
