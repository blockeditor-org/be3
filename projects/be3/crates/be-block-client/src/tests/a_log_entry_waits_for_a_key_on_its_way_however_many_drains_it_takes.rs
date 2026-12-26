use super::*;

/// A block is shared before its key is sealed to the member, who writes in its log meanwhile. The
/// entry is given back only for a log that stays short of what gives it a new key
/// (`WITHHELD_DRAINS`), not for a key that is merely on its way: it waits for that.
#[tokio::test]
async fn a_log_entry_waits_for_a_key_on_its_way_however_many_drains_it_takes() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let guest = harness.member(&owner, "guest@example.com").await;
    let public = owner.keys().contact(guest.account()).unwrap();
    let chat = workspace(&owner, "Chat").await;
    owner
        .grant(chat, guest.account(), be_block_graph::Access::Edit)
        .await
        .unwrap();
    guest.detach();
    let along = be_block_content::Along::default();
    let kept = guest.append(chat, "test.app", b"said", along).await;
    let Ok(Appended::Kept { id }) = kept else {
        panic!("an entry said offline is kept: {kept:?}");
    };
    let token = guest.token();
    let (connection, signed_in) =
        Connection::connect(&harness.url, &Clock::real(), &Credentials::Token(token))
            .await
            .expect("the server signs the device in");
    guest.attach(connection, signed_in.token.0).await.unwrap();
    for _ in 0..=crate::peer::WITHHELD_DRAINS {
        assert_eq!(guest.drain(|_| false).await.unwrap(), []);
        assert_eq!(guest.unsealed_entries(chat), [id]);
    }

    owner
        .seal_share(chat, guest.account(), &public)
        .await
        .unwrap();
    guest.keys_changed();
    let drained = guest.drain(|_| false).await.unwrap();
    assert!(
        matches!(drained[..], [Drained::Appended { id: sent, .. }] if sent == id),
        "sealed and sent once its key came: {drained:?}"
    );
    harness.stop().await;
}
