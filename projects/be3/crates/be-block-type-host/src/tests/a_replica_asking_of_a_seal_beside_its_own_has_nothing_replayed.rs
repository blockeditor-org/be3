use super::*;

use be_block_client::{Sealed, Write};
use be_block_commit::SealedThrough;
use be_block_session::Resume;

/// A replica asks how the commit it is on relates to a seal it heard of, only to pass over one
/// that is no news to it, while the order waits for the answer. The two hold entries their common
/// commit lacks, which a merge would replay: the answer comes without them.
#[test]
fn a_replica_asking_of_a_seal_beside_its_own_has_nothing_replayed() {
    with_test_types(|peer, _, _| async move {
        let block = block(&peer).await;
        let root = peer.local_head(block);
        let seal = async |text: &str, on, through: Option<u64>| {
            let mut content = base();
            content.set(0, text);
            let sealed = through.map(|sequence| SealedThrough {
                run: peer.first_run(),
                sequence,
                offline: false,
            });
            let write =
                Write::encoded(Sections::CONTENT_TYPE, content.parts(), on).sealed_through(sealed);
            match peer.seal(block, write).await.expect("the seal is kept") {
                Sealed::Sealed(commit) => commit,
                Sealed::Unchanged(_) => panic!("the content changed"),
            }
        };
        let ours = seal("ours", root, Some(2)).await;
        let kept = seal("kept", root, None).await;
        let theirs = seal("theirs", Some(kept), Some(1)).await;
        let merge = Resume::Merge {
            base: root,
            ours,
            theirs,
            unanswered: Vec::new(),
        };
        let relates = |named| {
            let order = crate::replicas::Order {
                local: Some(ours),
                on: Some(ours),
                replaced: None,
                run: peer.first_run(),
            };
            crate::replicas::relates(&peer, block, order, Some(theirs), named, false)
        };
        let (merges, shared) = relates(false).await.expect("they compare");
        assert_eq!(merges, merge);
        assert!(shared.is_some(), "a merge replays what both count");
        let asked = relates(true).await.expect("they compare");
        assert_eq!(asked, (merge, None));
    });
}
