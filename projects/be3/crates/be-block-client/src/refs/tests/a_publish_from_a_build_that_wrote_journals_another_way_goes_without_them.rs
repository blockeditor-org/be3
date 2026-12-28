use be_block_protocol::{ErrorCode, Journal, JournalBase, JournalSeal};

use super::*;

/// A commit made offline is still sent after an update that changed how journals are written: what
/// it said of its block's is let go of, and nothing else. Whether the server has its edits was said
/// of that journal too: refused for good, they are set aside rather than taken for kept there.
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
        journals: InJournals::default(),
    };
    let sealing = Pending {
        journals: InJournals {
            seal: Some(JournalSeal {
                tag: Hash::of(b"formats"),
                run,
                base: base.clone(),
            }),
            journaled: true,
            numbered: vec![Journal {
                tag: Hash::of(b"formats"),
                run,
                base,
                entries: Vec::new(),
                lost: false,
            }],
        },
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
    assert_eq!(read(&bytes), Op::Publish(sealing.clone()));

    let journals = kept_ops::JOURNALS.as_bytes();
    let mut another = bytes;
    let at = (0..another.len())
        .find(|at| another[*at..].starts_with(journals))
        .unwrap();
    another[at] ^= 1;
    let read = read(&another);
    assert_eq!(read, Op::Publish(bare));

    for (op, taken_back) in [(Op::Publish(sealing), true), (read, false)] {
        let Op::Publish(pending) = op else {
            unreachable!()
        };
        let (block, commit) = (pending.block, pending.commit);
        let refs = RefsDb::memory()
            .scope(Scope {
                server: "server".to_owned(),
                account: Uuid::new_v4(),
                organization: Uuid::new_v4(),
            })
            .unwrap();
        refs.push_publish(pending).unwrap();
        let why = Aside::Refused(ErrorCode::InvalidRequest);
        assert_eq!(
            refs.withdraw_numbered(block, commit, why).unwrap(),
            taken_back
        );
    }
}
