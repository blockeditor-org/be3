use super::*;

/// What was carried of a block's kept edits is opened only to tell which of them are to go with
/// damaged ones: a block with none is discarded though no key opens what it keeps.
#[tokio::test]
async fn a_block_whose_key_is_gone_is_discarded_with_nothing_damaged() {
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let (block, key) = {
        let peer = local_peer_with(account, organization, &file.open(), &store);
        let (block, _) = open_and_secret(&peer).await;
        let carried = crate::KeptCarried {
            through: 1,
            operation: Some(vec![1]),
        };
        let kept = crate::OpenEdits::default();
        (peer.keep_open_edits(block, kept, Vec::new(), Vec::new(), true, vec![carried]))
            .await
            .unwrap();
        peer.write_waiting().unwrap();
        let key = peer.known_summary(block).unwrap().key.unwrap();
        (block, key)
    };
    let gone = rusqlite::Connection::open(&file.0)
        .unwrap()
        .execute(
            "DELETE FROM refs WHERE kind = ?1 AND instr(key, ?2) > 0",
            rusqlite::params![refs::Table::Wrap.code(), key.as_bytes()],
        )
        .unwrap();
    assert!(gone > 0);

    let peer = local_peer_with(account, organization, &file.open(), &store);
    assert!(peer.discard_unsent(block).unwrap().is_empty());
}
