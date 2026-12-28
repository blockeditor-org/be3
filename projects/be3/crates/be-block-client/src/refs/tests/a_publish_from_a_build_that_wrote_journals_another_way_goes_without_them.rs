use be_block_protocol::{Journal, JournalBase, JournalSeal};

use super::*;

/// A commit made offline is still sent after an update that changed how journals are written: what
/// it said of its block's is let go of, and nothing else.
#[test]
fn a_publish_from_a_build_that_wrote_journals_another_way_goes_without_them() {
    let base = JournalBase {
        commit: None,
        sequence: 9,
        state: vec![10],
        parts: vec![Hash::of(b"part")],
    };
    let run = be_block_commit::Run {
        order: 5,
        number: 3,
    };
    let bare = Pending {
        block: Uuid::new_v4(),
        commit: CommitId::from_hash(Hash::of(b"commit")),
        expected: None,
        parents: Vec::new(),
        chunks: vec![Hash::of(b"chunk")],
        time: 5,
        pinned: false,
        whole: false,
        references: Vec::new(),
        metadata: vec![6],
        journal: None,
        journaled: true,
        numbered: Vec::new(),
    };
    let sealing = Pending {
        journal: Some(JournalSeal {
            tag: Hash::of(b"formats"),
            run,
            base: base.clone(),
        }),
        numbered: vec![Journal {
            tag: Hash::of(b"formats"),
            run,
            base,
            entries: Vec::new(),
            lost: false,
        }],
        ..bare.clone()
    };
    let kept = kept_ops::Waits::to(&Op::Publish(sealing.clone())).unwrap();
    let bytes = encode(&kept);
    let read = |bytes: &[u8]| {
        decode::<kept_ops::Waits>(bytes)
            .unwrap()
            .into_value()
            .unwrap()
    };
    assert_eq!(read(&bytes), Op::Publish(sealing));

    let journals = kept_ops::JOURNALS.as_bytes();
    let mut another = bytes;
    let mut found = 0;
    for at in 0..=another.len() - journals.len() {
        if another[at..].starts_with(journals) {
            another[at] ^= 1;
            found += 1;
        }
    }
    assert_eq!(found, 2);
    assert_eq!(read(&another), Op::Publish(bare));
}
