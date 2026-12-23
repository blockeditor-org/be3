use super::*;

/// As `an_edit_carried_over_a_restart_offline_is_numbered_here`, on a local account, which never
/// joins a server that would settle an edit left waiting.
#[test]
fn an_edit_carried_over_a_restart_on_a_local_account_is_numbered_here() {
    with_test_types(|_, shared, mut replicas| async move {
        let config = PeerConfig::new(
            "",
            be_block_keys::RecoveryPhrase::generate().secret(),
            Credentials::Header,
        );
        let peer = Peer::local(config, Uuid::now_v7(), Uuid::now_v7(), MemoryStore::new())
            .expect("the local account opens");
        carry_an_edit_never_sent_over_a_restart(&Arc::new(peer), &shared, &mut replicas).await;
    });
}
