use be_type_text::{TextBlock, TextContent};

use super::*;

/// The server took a block this device made and its answer was lost, and then the creation that
/// waits is damaged. Nothing offers to discard the block before the server was asked for it, and as
/// it has the block, the block stays with its keys, and what was made of it since is sent: also where
/// what the device kept of the block's log is damaged too, so it no longer knows which it made.
#[tokio::test]
async fn a_damaged_creation_the_server_took_unheard_is_settled_not_discarded() {
    for log_damaged in [false, true] {
        settled(log_damaged).await;
    }
}

async fn settled(log_damaged: bool) {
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
        let note = note_offline(&offline, "made away", team).await;
        offline.write_waiting().unwrap();
        note
    };
    // Sends it from what the device had kept by then, so the device hears no answer.
    let answered = RefsFile::new();
    std::fs::copy(&file.0, &answered.0).unwrap();
    let sent = harness.device(&owner, &answered.open(), &store).await;
    sent.drain(|_| false).await.unwrap();
    drop(sent);
    file.damage_waiting(note, 0);
    if log_damaged {
        let damaged = rusqlite::Connection::open(&file.0)
            .unwrap()
            .execute(
                "UPDATE refs SET value = X'' WHERE kind = ?1 AND instr(key, ?2) > 0",
                rusqlite::params![refs::Table::Logs.code(), note.as_bytes()],
            )
            .unwrap();
        assert_eq!(damaged, 1);
    }

    let offline = harness.offline(&owner, &file.open(), &store);
    let on = offline.local_head(note);
    let saved = offline.save(note, &TextBlock::of("and since"), on).await;
    saved.unwrap();
    assert!(offline.unsent().is_empty(), "the server may have it");
    assert!(discard_listed(&offline, note).is_empty());

    harness.reconnect(&offline, owner.token()).await;
    let drained = offline.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Created { block: note }),
        "{drained:?}"
    );
    assert!(offline.unsent().is_empty());
    assert_eq!(offline.pending().operations, 0);
    assert_eq!(text(&owner, note).await, "and since");
    let kind = offline.known_summary(note).map(|note| note.content_type);
    assert_eq!(kind, Some(TextContent::CONTENT_TYPE));
    harness.stop().await;
}
