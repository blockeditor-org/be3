use be_block_client::{Drained, Saved, Sealed, Write};
use be_block_content::Misread;
use be_block_store::ObjectStore;

use super::*;

/// What this device made of a block meets a version from the server that does not read: the person
/// is told in plain words, one of a newer build apart from a damaged one, and what they made waits.
#[test]
fn a_version_that_does_not_read_is_told_in_words_as_what_waits_meets_it() {
    with_another_device(async |peer, another, shared, mut replicas| {
        let block = block(&peer).await;
        let Ok(Saved::Published(head)) = peer.save(block, &base(), None).await else {
            panic!("the base publishes");
        };
        (another.summary(block).await).expect("the other device learns of it");
        let mut content = base();
        content.set(1, "ONE");
        let theirs = match another.save(block, &content, Some(head)).await {
            Ok(Saved::Published(theirs)) => theirs,
            saved => panic!("the other device publishes: {saved:?}"),
        };
        let edited = written(&peer, block, &[(2, "TWO")]).await;
        let sealed = peer.seal(block, Write::written(edited, Some(head))).await;
        let Ok(Sealed::Sealed(local)) = sealed else {
            panic!("the edit is sealed: {sealed:?}");
        };
        let commits = another.commits().vault().store();
        let sealed = (commits.get(theirs.hash()).expect("the store reads")).expect("held");

        for misread in [Misread::Newer, Misread::Damaged] {
            let mut spoiled = sealed.clone();
            match misread {
                // The tag's last letter tells one seal's form from the next's.
                Misread::Newer => {
                    assert_eq!(&spoiled[..4], b"be3K");
                    spoiled[3] = b'L';
                }
                Misread::Damaged => *spoiled.last_mut().expect("it has bytes") ^= 1,
            }
            let store = DEVICE_STORE.take().expect("a device signed in");
            store.answer(theirs.hash(), spoiled);
            DEVICE_STORE.set(Some(store));
            let diverged = Drained::Diverged {
                block,
                local,
                remote: Some(theirs),
            };
            let mut sent = crate::outbox::Sent::default();
            sent.hear(&peer, &[diverged]);
            replicas.settle_outbox((&peer, &shared), false, sent).await;
            assert_eq!(
                std::mem::take(&mut shared.lock().unwrap().reported),
                [be_block_content::uncombined("a block", Some(misread))]
            );
            assert_eq!(peer.pending_commits(block), [local], "it waits");
        }
    });
}
