use super::*;

const ROOTS: Listing = Listing::Children(BlockParent::Root);

/// What a server says of its blocks it says again: one kept row of it that does not read takes the
/// rest of them along, and the next connection lists from the start. A summary of a block whose
/// making has yet to be sent is said nowhere else, and keeps its scope from opening.
#[tokio::test]
async fn a_summary_that_does_not_read_is_listed_again_from_the_server() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let folder = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let folder = workspace(&laptop, "Team").await;
        laptop.list(ROOTS).await.unwrap();
        laptop.write_waiting().unwrap();
        folder
    };
    let damage = |block: Uuid| {
        let damaged = rusqlite::Connection::open(&file.0)
            .unwrap()
            .execute(
                "UPDATE refs SET value = X'ff' WHERE kind = ?1 AND key = ?2",
                rusqlite::params![
                    refs::Table::Summary.code(),
                    be_wasm_schema::encode(&block).unwrap()
                ],
            )
            .unwrap();
        assert_eq!(damaged, 1);
    };

    {
        let offline = harness.offline(&owner, &file.open(), &store);
        assert!(offline.kept_listing(ROOTS).await.is_some());
    }
    damage(folder);
    {
        let offline = harness.offline(&owner, &file.open(), &store);
        assert!(offline.kept_summary(folder).is_none());
        assert!(offline.kept_listing(ROOTS).await.is_none());
    }
    let made = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let listed = laptop.list(ROOTS).await.unwrap();
        assert!(listed.iter().any(|summary| summary.id == folder));
        laptop.write_waiting().unwrap();
        drop(laptop);
        let offline = harness.offline(&owner, &file.open(), &store);
        assert!(offline.kept_listing(ROOTS).await.is_some());
        let made = offline
            .create::<be_type_text::TextContent>(BlockParent::Block(folder))
            .await
            .unwrap();
        offline.write_waiting().unwrap();
        made
    };

    damage(made);
    let config = harness.config(&owner, &file.open());
    let error = Peer::cached(config, owner.account(), store.clone())
        .err()
        .expect("it does not open");
    assert!(error.misread().is_some(), "{error}");

    harness.stop().await;
}
