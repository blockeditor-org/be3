use super::*;

const ROOTS: Listing = Listing::Children(BlockParent::Root);

/// What a server says of its blocks it says again: one kept row of it that does not read takes the
/// rest of them along, and the next connection lists from the start. A summary of a block whose
/// making has yet to be sent is said nowhere else: it stays as it is, takes nothing along, and its
/// block alone does not open.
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
                "UPDATE refs SET value = X'' WHERE kind = ?1 AND key = ?2",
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
    for _ in 0..2 {
        let offline = harness.offline(&owner, &file.open(), &store);
        assert_eq!(offline.unread(made), Some(Misread::Damaged));
        assert_eq!(offline.unread(folder), None);
        let kept = offline.kept_listing(ROOTS).await;
        let kept = kept.expect("it takes no listing along").blocks;
        assert!(kept.iter().any(|summary| summary.id == folder));
        let within = Listing::Children(BlockParent::Block(folder));
        if let Ok(listed) = offline.listing(within).await {
            assert_eq!(listed.lacks, Some(Misread::Damaged));
        }
        let summary = offline.summary(made).await;
        let error = summary.expect_err("it is not said to be missing");
        assert_eq!(error.misread(), Some(Misread::Damaged));
        assert!(!error.is_lost_access());
        offline.write_waiting().unwrap();
    }

    harness.stop().await;
}
