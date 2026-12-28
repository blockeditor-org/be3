use super::*;

/// The device's notes of objects no block names yet are of every organization. A damaged
/// one goes, and leaves its object where it is: nothing else stops opening for it.
#[tokio::test]
async fn a_damaged_note_of_an_object_goes_and_the_device_opens() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let objects = {
        let refs = file.open();
        let laptop = harness.device(&owner, &refs, &store).await;
        let block = workspace(&laptop, "Team").await;
        let mut writer = laptop.part_writer(block).await.unwrap();
        writer.write(&pseudorandom(16 * 1024, 5)).unwrap();
        let written = writer.finish().unwrap();
        let part = written.part().expect("bytes were written");
        let objects = laptop.part_objects(&[part]).unwrap();
        drop(written);
        laptop.write_waiting().unwrap();
        objects
    };
    let unnamed = refs::Table::Unnamed.code();
    let database = || rusqlite::Connection::open(&file.0).unwrap();
    let damaged = database()
        .execute(
            "UPDATE refs SET value = substr(value, 1, length(value) - 1) WHERE kind = ?1",
            [unnamed],
        )
        .unwrap();
    assert_eq!(damaged, objects.len());

    let offline = harness.offline(&owner, &file.open(), &store);
    assert_eq!(offline.commits().vault().unnamed_count(), 0);
    assert_eq!(offline.collect_unnamed(&Default::default()).unwrap(), 0);
    for object in &objects {
        assert!(store.has(*object).unwrap(), "{object} stays");
    }
    offline.write_waiting().unwrap();
    let left: i64 = database()
        .query_row(
            "SELECT COUNT(*) FROM refs WHERE kind = ?1",
            [unnamed],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(left, 0, "it is not read again");

    harness.stop().await;
}
