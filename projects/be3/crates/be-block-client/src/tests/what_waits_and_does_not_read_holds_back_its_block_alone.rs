use be_type_text::TextBlock;

use super::*;

/// An operation a newer build wrote, or a damaged one, does not keep the account from opening: all
/// that was made offline of other blocks goes up, and what was made of its own waits, with what was
/// made in a block it makes, until a build reads it. A block is not made while what waits of it does
/// not read: that may move it from where others would see it.
#[tokio::test]
async fn what_waits_and_does_not_read_holds_back_its_block_alone() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let (team, first, second) = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let team = workspace(&laptop, "Team").await;
        let mut notes = Vec::new();
        for _ in 0..2 {
            notes.push(note_offline(&laptop, "before", team).await);
        }
        laptop.drain(|_| false).await.unwrap();
        (team, notes[0], notes[1])
    };
    let write = async |peer: &Peer<MemoryStore>, note: Uuid, said: &str| {
        let on = peer.local_head(note);
        peer.save(note, &TextBlock::of(said), on).await.unwrap();
    };
    let (made, inside, later) = {
        let offline = harness.offline(&owner, &file.open(), &store);
        write(&offline, first, "away").await;
        write(&offline, second, "away").await;
        let made = note_offline(&offline, "made away", team).await;
        let inside = note_offline(&offline, "in it", made).await;
        let later = note_offline(&offline, "made, and more", team).await;
        offline.write_waiting().unwrap();
        (made, inside, later)
    };

    // Turns the first operation of each of `first` and `made`, and the second of `later`, into one
    // of another kind, or back.
    let turn = || {
        let database = rusqlite::Connection::open(&file.0).unwrap();
        for (block, nth) in [(first, 0), (made, 0), (later, 1)] {
            let (key, mut value): (Vec<u8>, Vec<u8>) = database
                .query_row(
                    "SELECT key, value FROM refs WHERE kind = ?1 AND instr(value, ?2) > 0
                     ORDER BY key LIMIT 1 OFFSET ?3",
                    rusqlite::params![refs::Table::Outbox.code(), block.as_bytes(), nth],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .unwrap();
            // Its block, whether it makes that (told only if so), then the operation: a field
            // and its length, and the kind of operation, which becomes one no build has.
            let kind = match block == made {
                true => 28,
                false => 26,
            };
            value[kind] ^= 0x80;
            database
                .execute(
                    "UPDATE refs SET value = ?2 WHERE kind = ?1 AND key = ?3",
                    rusqlite::params![refs::Table::Outbox.code(), value, key],
                )
                .unwrap();
        }
    };
    turn();

    {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        write(&laptop, first, "away, and since").await;
        let outcomes = laptop.drain(|_| false).await.unwrap();
        let failed: Vec<Uuid> = (outcomes.iter())
            .filter_map(|outcome| match outcome {
                Drained::Failed { block, .. } => Some(*block),
                _ => None,
            })
            .collect();
        assert_eq!(failed, [first, made, later], "{outcomes:?}");
        assert_eq!(text(&owner, second).await, "away");
        assert_eq!(text(&owner, first).await, "before");
        assert!(owner.summary(made).await.is_err());
        assert!(owner.summary(later).await.is_err());
        assert!(laptop.uncreated(made) && laptop.uncreated(inside));
        assert_eq!(text(&laptop, first).await, "away, and since");
        laptop.write_waiting().unwrap();
    }
    turn();
    let laptop = harness.device(&owner, &file.open(), &store).await;
    laptop.drain(|_| false).await.unwrap();
    assert_eq!(laptop.pending().operations, 0);
    assert_eq!(text(&owner, first).await, "away, and since");
    assert_eq!(text(&owner, made).await, "made away");
    assert_eq!(text(&owner, inside).await, "in it");
    assert_eq!(text(&owner, later).await, "made, and more");

    harness.stop().await;
}
