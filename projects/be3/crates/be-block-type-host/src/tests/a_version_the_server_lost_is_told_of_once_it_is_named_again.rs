use be_block_client::{Drained, Saved, Sealed, Write};

use super::*;

/// What this device made of a block meets a head the server names but has no longer. One replaced
/// meanwhile is gone too, so nothing is said until the server names that head again as what waits is
/// next sent. Then the person is told in plain words, and what they made waits, until the block is
/// saved anew.
#[test]
fn a_version_the_server_lost_is_told_of_once_it_is_named_again() {
    with_another_device(async |peer, another, shared, mut replicas| {
        let block = block(&peer).await;
        let Ok(Saved::Published(head)) = peer.save(block, &base(), None).await else {
            panic!("the base publishes");
        };
        (another.summary(block).await).expect("the other device learns of it");
        let edited = written(&peer, block, &[(2, "TWO")]).await;
        let sealed = peer.seal(block, Write::written(edited, Some(head))).await;
        let Ok(Sealed::Sealed(local)) = sealed else {
            panic!("the edit is sealed: {sealed:?}");
        };
        let mut on = head;
        let mut saves = async |lost: bool| {
            let mut content = base();
            content.set(1, "ONE");
            content.set(3, &on.to_string());
            let saved = another.save(block, &content, Some(on)).await;
            let Ok(Saved::Published(theirs)) = saved else {
                panic!("the other device publishes: {saved:?}");
            };
            on = theirs;
            if lost {
                lose_everywhere(theirs.hash());
            }
            theirs
        };
        let mut told = async |theirs| {
            let diverged = Drained::Diverged {
                block,
                local,
                remote: Some(theirs),
            };
            let drained = peer.drain(|_| false).await.expect("the server answers");
            assert_eq!(drained, [diverged]);
            let mut sent = crate::outbox::Sent::default();
            sent.hear(&peer, &drained);
            replicas.settle_outbox((&peer, &shared), false, sent).await;
            std::mem::take(&mut shared.lock().unwrap().reported)
        };

        let first = saves(true).await;
        assert_eq!(told(first).await, [""; 0], "it may have been replaced");
        let second = saves(true).await;
        assert_eq!(told(second).await, [""; 0], "it was");
        assert_eq!(
            told(second).await,
            [be_block_content::uncombined("a block", None)]
        );
        assert_eq!(peer.pending_commits(block), [local], "it waits");

        let whole = saves(false).await;
        assert_eq!(told(whole).await, [""; 0]);
        assert_ne!(peer.known_remote_head(block), Some(whole), "they combine");
    });
}
