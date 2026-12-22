use super::*;

use be_block_client::{Sealed, Write};
use be_block_protocol::{Journal, JournalBase};
use be_block_session::{OpId, Submission};
use be_lib_parts::Hash;

/// A device numbers an edit offline and seals it, takes the server's journal again as it
/// reconnects, and numbers another edit offline: the same number, by the same replica, on the
/// same base and in the same run. The journal is opened with the first seal as a head to merge:
/// taken as holding the second edit, the seal would be all that is left of it.
#[test]
fn a_seal_of_an_earlier_offline_order_holds_nothing_of_the_next() {
    with_test_types(|peer, _, _| async move {
        let block = block(&peer).await;
        let tag = Hash::from_bytes([1; 32]);
        let base = JournalBase {
            commit: peer.local_head(block),
            sequence: 0,
            state: Vec::new(),
            parts: Vec::new(),
        };
        let servers = Journal {
            tag,
            run: peer.first_run(),
            base: base.clone(),
            entries: Vec::new(),
            lost: false,
        };
        let numbers = |counter| {
            let submission = Submission {
                id: OpId { origin: 9, counter },
                base: 0,
                barrier: false,
                payload: vec![1],
            };
            peer.submit(block, tag, submission, false)
        };
        peer.keep_journal(block, &servers)
            .expect("the server's journal is kept");
        numbers(1).await.expect("the first edit is numbered");
        let through = crate::replicas::sealed_in(&peer, block, true, 1, peer.first_run()).expect("the order has a name");
        let mut content = super::base();
        content.set(0, "sealed");
        let write = Write::encoded(Sections::CONTENT_TYPE, content.parts(), base.commit)
            .sealed_through(Some(through));
        let Ok(Sealed::Sealed(sealed)) = peer.seal(block, write).await else {
            panic!("the first edit is sealed");
        };
        let opens = || {
            let (journal, _, _, sealed) =
                crate::replicas::journal_for(&peer, block, None, false, Some(sealed))
                    .expect("the journal opens");
            (
                journal.map_or(0, |journal| journal.entries.len()),
                sealed.map(|head| (head.commit, head.through)),
            )
        };
        assert_eq!(opens(), (1, Some((sealed, 1))), "it holds its own order");

        peer.keep_journal(block, &servers)
            .expect("the server's journal is kept again");
        numbers(2).await.expect("the second edit is numbered");
        assert_eq!(opens(), (1, None), "it holds nothing of the next");
    });
}
