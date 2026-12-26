use super::*;

/// An owner's device revokes a reader and the answer is lost; an entry said offline waits. While
/// the server goes on withholding the team's log no new key can seal it, and after
/// `WITHHELD_DRAINS` drains it is given back with why, never sent under the epoch the reader
/// holds, for the person to send again or let go.
#[tokio::test]
async fn a_log_entry_whose_new_key_never_comes_is_given_back_after_some_drains() {
    let lost = LostRevocation::start().await;
    let device = &lost.tablet;
    let along = be_block_content::Along::default;
    let kept = device
        .append(lost.note, "test.app", b"said", along())
        .await
        .unwrap();
    let Appended::Kept { id } = kept else {
        panic!("an entry said offline is kept: {kept:?}");
    };
    lost.reconnect().await;
    let revocation = withhold_newest(&lost.harness, device.organization(), Some(lost.team));
    let grant = withhold_newest(&lost.harness, device.organization(), Some(lost.team));
    for _ in 1..crate::peer::WITHHELD_DRAINS {
        assert_eq!(device.drain(|_| false).await.unwrap(), []);
        assert_eq!(device.unsealed_entries(lost.note), [id]);
    }
    let drained = device.drain(|_| false).await.unwrap();
    assert!(
        matches!(drained[..], [Drained::NotAppended { id: given, .. }] if given == id),
        "an entry whose key never comes waits unsaid: {drained:?}"
    );
    assert_eq!(device.pending().operations, 0);
    let refused = device.refused_entries(lost.note);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].payload, b"said");
    assert!(!refused[0].why.is_empty(), "it says why");

    grant.serve(&lost.harness);
    revocation.serve(&lost.harness);
    device.let_go_refused(lost.note, id).unwrap();
    let sent = device
        .append(lost.note, "test.app", b"said", along())
        .await
        .unwrap();
    assert!(matches!(sent, Appended::Logged { .. }), "{sent:?}");
    lost.stop().await;
}
