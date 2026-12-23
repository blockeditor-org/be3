use be_block_protocol::{JournalBase, JournalSeal};

use super::*;
use crate::backup::{self, BackupKey, Directory};

/// A phone hears three edits numbered, and the server is lost and restored from a backup taken
/// after the first. Others number two there, and the phone returns with the seal it made of the
/// three it heard. Its numbers name other entries than the restored server's: the seal takes the
/// head, and the journal keeps every entry numbered since.
#[tokio::test]
async fn a_seal_from_before_a_restore_trims_nothing_numbered_since() {
    let harness = Harness::start().await;
    let mut phone = harness.member("phone@example.com").await;
    let organization = phone.organization("notes").await;
    let block = phone.create_block(BlockParent::Root).await;
    let author = Author::new(phone.id());
    let first = author.compose(b"saved\n", 1_000, None);
    let _ = phone
        .publish(&author, block, first.0, first.1.clone(), None, 1_000)
        .await;
    phone.join_session(block).await;
    phone.submit(block, 7, 1, 0, b"one".to_vec()).await.unwrap();

    let target = Directory(harness.directory.with_extension("backup"));
    let key = BackupKey::generate();
    backup::backup(
        &harness.directory,
        None,
        &target,
        &key,
        std::time::SystemTime::now(),
    )
    .expect("the server is backed up");
    for counter in 2..=3 {
        phone
            .submit(block, 7, counter, counter - 1, b"an edit".to_vec())
            .await
            .unwrap();
    }
    let heard = phone.journal_of(block).await.expect("the phone's journal");
    assert_eq!(heard.entries.len(), 3);

    let restored = harness.directory.with_extension("restored");
    backup::restore(&target, &key, &restored, None, None).expect("the backup restores");
    let token = phone.token.clone();
    harness.stop().await;
    let revived = Harness::at(restored).await;
    let mut laptop = revived.second_connection(&token, organization).await;
    laptop.join_session(block).await;
    for counter in 1..=2 {
        laptop
            .submit(block, 8, counter, counter, b"numbered since".to_vec())
            .await
            .unwrap();
    }

    let mut phone = revived.second_connection(&token, organization).await;
    let sealed = author.compose(b"the three heard\n", 2_000, Some(first.0));
    let seal = JournalSeal {
        tag: heard.tag,
        run: heard.run,
        base: JournalBase {
            commit: Some(sealed.0),
            sequence: 3,
            state: Vec::new(),
            parts: Vec::new(),
        },
    };
    let answered = phone
        .seal(
            &author,
            block,
            sealed.0,
            sealed.1,
            Some(first.0),
            2_000,
            Some(seal),
        )
        .await;
    assert!(
        matches!(
            answered,
            Ok(be_block_protocol::PublishOutcome::Published(_))
        ),
        "{answered:?}"
    );
    let journal = laptop.journal_of(block).await.expect("the journal");
    let kept: Vec<_> = journal
        .entries
        .iter()
        .map(|entry| (entry.sequence, entry.origin))
        .collect();
    assert_eq!(kept, [(1, 7), (2, 8), (3, 8)]);
    revived.stop().await;
    let _ = std::fs::remove_dir_all(&target.0);
}
