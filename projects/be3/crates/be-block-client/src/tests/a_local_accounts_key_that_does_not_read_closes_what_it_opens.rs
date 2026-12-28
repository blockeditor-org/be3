use super::*;

/// A local account has no server to give a key again: one that does not read stays as it is, and
/// what it opens says so. The account's other blocks open.
#[tokio::test]
async fn a_local_accounts_key_that_does_not_read_closes_what_it_opens() {
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let (closed, other) = {
        let peer = local_peer_with(account, organization, &file.open(), &store);
        let notes = open_and_secret(&peer).await;
        peer.write_waiting().unwrap();
        notes
    };
    let key = {
        let peer = local_peer_with(account, organization, &file.open(), &store);
        assert_eq!(peer.unread(closed), None);
        peer.known_summary(closed).unwrap().key.unwrap()
    };
    let damaged = rusqlite::Connection::open(&file.0)
        .unwrap()
        .execute(
            "UPDATE refs SET value = X'ff' WHERE kind = ?1 AND instr(key, ?2) > 0",
            rusqlite::params![refs::Table::Wrap.code(), key.as_bytes()],
        )
        .unwrap();
    assert!(damaged > 0);

    for _ in 0..2 {
        let peer = local_peer_with(account, organization, &file.open(), &store);
        assert_eq!(peer.unread(closed), Some(Misread::Damaged));
        assert_eq!(peer.unread(other), None);
        assert_eq!(text(&peer, other).await, "Private");
        peer.write_waiting().unwrap();
    }
}
