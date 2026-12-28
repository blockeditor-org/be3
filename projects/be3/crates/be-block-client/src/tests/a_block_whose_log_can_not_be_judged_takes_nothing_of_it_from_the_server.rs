use super::*;

/// The head a device keeps of a log, and the fork it found of one, are what it holds the server's
/// log against. Where one does not read, reading the log's end, as an unread count does without
/// the block open, takes nothing in its place, now or after a restart; and what waits to be sent
/// to the log waits, which is told once.
#[tokio::test]
async fn a_block_whose_log_can_not_be_judged_takes_nothing_of_it_from_the_server() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let chat = workspace(&owner, "Chat").await;
    let append = async |peer: &Peer<MemoryStore>, text: &str| {
        let along = be_block_content::Along::default();
        peer.append(chat, "test.app", text.as_bytes(), along)
            .await
            .unwrap();
    };
    append(&owner, "one").await;
    append(&owner, "two").await;
    let mut kept = Vec::new();
    for table in [refs::Table::LogHead, refs::Table::LogForks] {
        let (file, store) = (RefsFile::new(), MemoryStore::new());
        let phone = harness.device(&owner, &file.open(), &store).await;
        assert_eq!(phone.read_log(chat, 0, 10).await.unwrap().entries.len(), 2);
        drop(phone);
        let phone = harness.offline(&owner, &file.open(), &store);
        append(&phone, "three, away").await;
        append(&phone, "four, away").await;
        phone.write_waiting().unwrap();
        drop(phone);
        let damaged = rusqlite::Connection::open(&file.0)
            .unwrap()
            .execute(
                "INSERT OR REPLACE INTO refs (server, account, organization, kind, key, value)
                 SELECT server, account, organization, ?1, key, X'ff' FROM refs
                 WHERE kind = ?2 AND instr(key, ?3) > 0",
                rusqlite::params![
                    table.code(),
                    refs::Table::LogHead.code(),
                    chat.as_bytes()
                ],
            )
            .unwrap();
        assert_eq!(damaged, 1);
        kept.push((table, file, store));
    }
    append(&owner, "three").await;

    for (table, file, store) in &kept {
        for _ in 0..2 {
            let phone = harness.device(&owner, &file.open(), store).await;
            assert_eq!(phone.unread(chat), Some(Misread::Damaged), "{table:?}");
            let read = phone.read_log_tail(chat, 10).await;
            match table {
                refs::Table::LogHead => assert!(read.is_err(), "nothing of it can be told"),
                _ => assert_eq!(read.unwrap().head.size, 2, "what it kept before"),
            }
            let drained = phone.drain(|_| false).await.unwrap();
            assert!(
                matches!(&drained[..], [Drained::Failed { block, .. }] if *block == chat),
                "{table:?}: {drained:?}"
            );
            phone.write_waiting().unwrap();
        }
        let left: Vec<u8> = rusqlite::Connection::open(&file.0)
            .unwrap()
            .query_row(
                "SELECT value FROM refs WHERE kind = ?1 AND instr(key, ?2) > 0",
                rusqlite::params![table.code(), chat.as_bytes()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(left, [0xff], "{table:?} stays as it is");
    }
    assert_eq!(owner.read_log(chat, 0, 10).await.unwrap().head.size, 3);
    harness.stop().await;
}
