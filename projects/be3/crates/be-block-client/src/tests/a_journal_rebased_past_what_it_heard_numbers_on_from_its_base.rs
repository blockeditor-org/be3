use be_block_commit::CommitId;
use be_block_protocol::{JournalBase, JournalEntry};
use be_lib_parts::Hash;

use super::*;

/// A seal can hold entries this device's journal lacks: the journal then goes
/// on from the seal, so what it numbers offline comes after everything the replica applied.
#[test]
fn a_journal_rebased_past_what_it_heard_numbers_on_from_its_base() {
    let refs = refs::RefsDb::memory()
        .scope(refs::Scope {
            server: "server".to_owned(),
            account: Uuid::new_v4(),
            organization: Uuid::new_v4(),
        })
        .unwrap();
    let block = Uuid::new_v4();
    let tag = Hash::of(b"the counter's module");
    refs.append_journal(
        block,
        tag,
        vec![JournalEntry {
            sequence: 1,
            origin: 1,
            counter: 1,
            base: 0,
            floor: 0,
            received: Some(1_000),
            payload: vec![1],
        }],
    )
    .unwrap();
    refs.rebase_journal(
        block,
        tag,
        refs.first_run(),
        JournalBase {
            commit: Some(CommitId::from_hash(Hash::of(b"the seal"))),
            sequence: 3,
            state: Vec::new(),
            parts: Vec::new(),
        },
    )
    .unwrap();
    let offline = refs
        .number_offline(
            block,
            tag,
            be_block_session::Submission {
                id: be_block_session::OpId {
                    origin: 1,
                    counter: 4,
                },
                base: 3,
                barrier: false,
                payload: vec![4],
            },
        )
        .unwrap();
    assert_eq!(offline.sequence, 4);
}
