use super::*;
use be_block_protocol::{Journal, JournalBase, JournalEntry};
use be_type_text::{TextBlock, TextContent};

/// Offline, one of the blocks read together has a journal on this device that does not open: its
/// reader is told so, rather than handed content that lacks what the journal holds, and the
/// others read as they are.
#[tokio::test]
async fn a_block_whose_journal_does_not_open_leaves_the_others_read() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let team = workspace(&laptop, "Team").await;
    let mut notes = Vec::new();
    for words in ["one", "two"] {
        let note = laptop
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap();
        saved(&laptop, note, &[words]).await;
        notes.push((note, None));
    }
    laptop.read_contents(&notes).await.unwrap();
    drop(laptop);

    let offline = harness.offline(&owner, &refs, &store);
    let locked = notes[0].0;
    let journal = Journal {
        tag: be_lib_parts::Hash::of(b"the text's module"),
        run: offline.first_run(),
        base: JournalBase {
            commit: offline.held_head(locked),
            sequence: 0,
            state: Vec::new(),
            parts: Vec::new(),
        },
        entries: vec![JournalEntry {
            sequence: 1,
            origin: 1,
            counter: 1,
            base: 0,
            floor: 0,
            received: None,
            payload: b"sealed under no key".to_vec(),
        }],
        lost: false,
    };
    offline.keep_journal(locked, &journal).unwrap();

    let read = offline.read_contents(&notes).await.unwrap();
    assert!(read[0].journal.is_err());
    assert!(matches!(read[1].journal, Ok(None)));
    let two = read[1].stored.as_ref().map(|stored| stored.bytes.clone());
    assert_eq!(two, Some(TextBlock::of("two").encode()));

    harness.stop().await;
}
