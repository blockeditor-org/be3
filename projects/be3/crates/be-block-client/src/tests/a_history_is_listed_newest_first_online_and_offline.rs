use super::*;

use be_type_text::{TextBlock, TextContent};

/// What the server lists of a block and what the device holds of it once it is offline are one
/// list, newest first.
#[tokio::test]
async fn a_history_is_listed_newest_first_online_and_offline() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let team = workspace(&laptop, "Team").await;
    let note = laptop
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let (mut head, mut commits) = (None, Vec::new());
    for word in ["one", "two", "three"] {
        // Bookmarked, as the server keeps only some of the others made within a minute.
        head = laptop
            .bookmark(note, &TextBlock::of(word), head, word)
            .await
            .unwrap()
            .published();
        commits.push(head.unwrap());
    }
    let newest_first = marked(&commits, commits[2]);
    assert_eq!(listed(&laptop, note).await, newest_first, "online");
    drop(laptop);

    let offline = harness.offline(&owner, &refs, &store);
    assert!(!offline.is_attached());
    assert_eq!(listed(&offline, note).await, newest_first, "offline");

    harness.stop().await;
}
