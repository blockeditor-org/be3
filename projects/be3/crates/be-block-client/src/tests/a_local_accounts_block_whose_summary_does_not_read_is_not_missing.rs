use super::*;

/// Nothing says a local account's block again: one whose summary does not read is damaged rather
/// than missing, as what is missing is made anew, and where it lies says that it is not all there.
#[tokio::test]
async fn a_local_accounts_block_whose_summary_does_not_read_is_not_missing() {
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let (damaged, other) = {
        let peer = local_peer_with(account, organization, &file.open(), &store);
        let made = (workspace(&peer, "One").await, workspace(&peer, "Two").await);
        peer.write_waiting().unwrap();
        made
    };
    let changed = rusqlite::Connection::open(&file.0)
        .unwrap()
        .execute(
            "UPDATE refs SET value = X'' WHERE kind = ?1 AND key = ?2",
            rusqlite::params![
                refs::Table::Summary.code(),
                be_wasm_schema::encode(&damaged).unwrap()
            ],
        )
        .unwrap();
    assert_eq!(changed, 1);

    let peer = local_peer_with(account, organization, &file.open(), &store);
    let error = peer.summary(damaged).await.expect_err("it does not read");
    assert_eq!(error.misread(), Some(Misread::Damaged));
    let root = Listing::Children(BlockParent::Root);
    let listed = peer.listing(root).await.unwrap();
    assert_eq!(listed.lacks, Some(Misread::Damaged));
    let ids: Vec<Uuid> = listed.blocks.iter().map(|summary| summary.id).collect();
    assert_eq!(ids, [other]);
    let within = Listing::Children(BlockParent::Block(other));
    assert_eq!(peer.listing(within).await.unwrap().lacks, None);
    let nowhere = peer.summary(Uuid::now_v7()).await;
    assert!(nowhere.expect_err("it is nowhere").is_lost_access());
}
