use be_block_commit::CommitId;
use be_block_protocol::{ErrorCode, JournalBase, JournalSeal};
use be_lib_parts::Hash;
use uuid::Uuid;

use super::*;

/// A seal of the server's order the server refuses is taken back, with the seals on it, as the
/// server's journal holds its edits. A merge that only has the journal start from an earlier
/// seal stays, as does a seal such a merge goes on: it holds edits made offline too.
#[test]
fn only_a_seal_the_servers_journal_holds_is_taken_back() {
    let refs = RefsDb::memory()
        .scope(Scope {
            server: "server".to_owned(),
            account: Uuid::new_v4(),
            organization: Uuid::new_v4(),
        })
        .unwrap();
    let named = |name: &str| CommitId::from_hash(Hash::of(name.as_bytes()));
    let push = |block, commit, on, journal: Option<CommitId>| {
        refs.push_publish(Pending {
            block,
            commit,
            expected: Some(on),
            parents: vec![on],
            chunks: Vec::new(),
            time: 0,
            pinned: false,
            references: Vec::new(),
            metadata: Vec::new(),
            journal: journal.map(|base| JournalSeal {
                tag: Hash::of(b"tag"),
                run: 0,
                base: JournalBase {
                    commit: Some(base),
                    sequence: 1,
                    state: Vec::new(),
                    parts: Vec::new(),
                },
            }),
        })
        .unwrap();
    };
    let waiting = |block| refs.pending_for(block).len();
    let why = Aside::Refused(ErrorCode::InvalidRequest);
    let (remote, seal, next, merge) = (
        named("remote"),
        named("seal"),
        named("next"),
        named("merge"),
    );

    let sealed = Uuid::new_v4();
    push(sealed, seal, remote, Some(seal));
    push(sealed, next, seal, Some(next));
    assert!(refs.withdraw_numbered(sealed, seal, why).unwrap());
    assert_eq!(waiting(sealed), 0);
    assert!(refs.left_aside(sealed, seal) && refs.left_aside(sealed, next));

    let merged = Uuid::new_v4();
    push(merged, seal, remote, Some(seal));
    push(merged, merge, seal, Some(seal));
    assert!(!refs.withdraw_numbered(merged, merge, why).unwrap());
    assert!(!refs.withdraw_numbered(merged, seal, why).unwrap());
    assert_eq!(waiting(merged), 2, "an edit made offline was dropped");
}
