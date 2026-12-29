use be_type_text::{TextBlock, TextContent};

use super::*;

/// The last of five saves of a note the server does not have yet is damaged. Its making is not, so
/// discarding that takes the one save: the note stays with four, and is sent so. It needs no word
/// of the server's first.
#[tokio::test]
async fn a_file_not_sent_yet_stays_with_what_was_saved_before_the_damage() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let team = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let team = workspace(&laptop, "Team").await;
        laptop.write_waiting().unwrap();
        team
    };
    let note = {
        let offline = harness.offline(&owner, &file.open(), &store);
        let note = made_offline::<TextContent>(&offline, "Note", team).await;
        for said in ["one", "two", "three", "four", "five"] {
            let on = offline.local_head(note);
            (offline.save(note, &TextBlock::of(said), on).await).unwrap();
        }
        offline.write_waiting().unwrap();
        note
    };
    // Its making waits first, then the saves.
    file.damage_waiting(note, 5);

    let offline = harness.offline(&owner, &file.open(), &store);
    assert_eq!(text(&offline, note).await, "five");
    let gone = offline.discard_unsent(note, Some(crate::Unsendable::Damaged));
    assert_eq!(gone.unwrap(), [(note, false)]);
    offline.replica_gone(note);
    assert!(offline.unsent().is_empty());
    assert_eq!(text(&offline, note).await, "four");

    harness.reconnect(&offline, owner.token()).await;
    offline.drain(|_| false).await.unwrap();
    assert_eq!(offline.pending().operations, 0);
    assert_eq!(text(&owner, note).await, "four");
    harness.stop().await;
}
