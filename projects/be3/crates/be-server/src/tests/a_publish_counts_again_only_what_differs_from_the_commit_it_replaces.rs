use super::*;

use std::collections::BTreeMap;

use be_block_graph::SEARCH_INDEX_TYPE;
use rusqlite::Connection;

/// Each object's count as the server wrote it, by the row holding it: a count written again is a
/// row of its own.
fn counts(database: &Connection) -> BTreeMap<String, (i64, i64)> {
    database
        .prepare("SELECT hash, rowid, count FROM object_refs")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn by_hash(counts: &BTreeMap<String, (i64, i64)>) -> BTreeMap<String, i64> {
    counts
        .iter()
        .map(|(hash, (_, count))| (hash.clone(), *count))
        .collect()
}

/// What the counts and the only account's storage come to, counted from what holds each object.
fn held(database: &Connection) -> (BTreeMap<String, i64>, u64) {
    let held: BTreeMap<String, i64> = database
        .prepare(
            "SELECT hash, COUNT(*) FROM (SELECT hash FROM commit_objects
             UNION ALL SELECT hash FROM block_objects) GROUP BY hash",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let bytes = held
        .keys()
        .map(|hash| {
            database
                .query_row(
                    "SELECT bytes FROM object_sizes WHERE hash = ?1",
                    [hash],
                    |row| row.get::<_, u64>(0),
                )
                .unwrap()
        })
        .sum();
    (held, bytes)
}

/// A publish that replaces the commit before it writes the counts of only what the two do not
/// both hold, and one that fails once they are taken leaves them as they were. Either way every
/// count, and what the account is charged, is what its blocks hold.
#[tokio::test]
async fn a_publish_counts_again_only_what_differs_from_the_commit_it_replaces() {
    let harness = Harness::start().await;
    let mut client = harness.member("indexer@example.com").await;
    let author = Author::new(client.id());
    client.organization("notes").await;
    let workspace = client.create_block(BlockParent::Root).await;
    let index = Uuid::new_v4();
    let key = Uuid::new_v4();
    client
        .create_typed(
            index,
            SEARCH_INDEX_TYPE,
            BlockParent::Block(workspace),
            key,
            KeySet {
                keys: vec![row(key, index, KeyKind::Data)],
                wrapped: Vec::new(),
            },
        )
        .await;
    let database = metadata_database(&harness.directory);

    // All in one of the type's slots, so each commit replaces the one before.
    let slot = 10 * be_block_commit::MINUTE;
    let slot = (be_block_commit::now_milliseconds() / slot - 1) * slot;
    let mut content: Vec<u8> = (0..4096u32)
        .flat_map(|at| at.wrapping_mul(2_654_435_761).to_le_bytes())
        .collect();
    let mut head = None;
    let mut before: Option<(Vec<Hash>, BTreeMap<String, (i64, i64)>)> = None;
    for step in 0..4 {
        *content.last_mut().unwrap() = step;
        let time = slot + i64::from(step);
        let (commit, chunks) = author.compose(&content, time, head);
        let published = client
            .publish(&author, index, commit, chunks.clone(), head, time)
            .await;
        assert!(published.is_ok(), "{published:?}");
        assert_eq!(client.history(index).await.len(), 1, "it replaced the last");
        head = Some(commit);

        let now = counts(&database);
        let (each, bytes) = held(&database);
        assert_eq!(
            by_hash(&now),
            each,
            "each object counted once for each commit holding it"
        );
        assert_eq!(client.storage().await.unwrap().held, bytes);
        if let Some((last, counted)) = &before {
            let shared: Vec<String> = last
                .iter()
                .filter(|hash| chunks.contains(hash))
                .map(|hash| hash.to_hex())
                .collect();
            assert!(!shared.is_empty(), "the two commits share objects");
            for hash in shared {
                assert_eq!(now[&hash], counted[&hash], "{hash} was written again");
            }
        }
        before = Some((chunks, now));
    }

    // The head moves after the commit's objects are counted and before the last one's are let go.
    database
        .execute_batch(
            "CREATE TRIGGER fails BEFORE UPDATE OF head ON blocks
             BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
        )
        .unwrap();
    let (counted, storage) = (counts(&database), client.storage().await.unwrap());
    *content.first_mut().unwrap() ^= 1;
    let time = slot + 10;
    let (commit, chunks) = author.compose(&content, time, head);
    let failed = client
        .publish(&author, index, commit, chunks.clone(), head, time)
        .await;
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(
        counts(&database),
        counted,
        "a failed publish counts nothing"
    );
    assert_eq!(client.storage().await.unwrap().held, storage.held);

    database.execute_batch("DROP TRIGGER fails").unwrap();
    let published = client
        .publish(&author, index, commit, chunks, head, time)
        .await;
    assert!(published.is_ok(), "{published:?}");
    let (each, bytes) = held(&database);
    assert_eq!(
        by_hash(&counts(&database)),
        each,
        "the publish sent again counts each object once"
    );
    assert_eq!(client.storage().await.unwrap().held, bytes);
    harness.stop().await;
}
