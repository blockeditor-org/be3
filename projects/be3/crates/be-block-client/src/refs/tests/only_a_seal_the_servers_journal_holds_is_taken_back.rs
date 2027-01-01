use be_block_commit::CommitId;
use be_block_protocol::ErrorCode;
use be_lib_parts::Hash;
use uuid::Uuid;

use super::*;

/// A seal of the server's order the server refuses is taken back, with the seals on it, as the
/// server's journal holds its edits. A merge that holds edits made offline too stays, as does a
/// seal such a merge goes on.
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
    let (remote, seal, next, merge) = (
        named("remote"),
        named("seal"),
        named("next"),
        named("merge"),
    );
    let (before, merge_of_before) = (named("before"), named("merge of before"));
    let push = |block, commit, on, journaled| {
        refs.push_publish(Pending {
            block,
            commit,
            expected: Some(on),
            parents: match commit {
                _ if commit == merge => vec![on, seal],
                _ if commit == merge_of_before => vec![on, before],
                _ => vec![on],
            },
            chunks: Vec::new(),
            time: 0,
            pinned: false,
            whole: false,
            references: Vec::new(),
            metadata: Vec::new(),
            journals: InJournals {
                journaled,
                ..InJournals::default()
            },
        })
        .unwrap();
    };
    let waiting = |block| refs.pending_for(block, |ops| ops.count());
    let why = Aside::Refused(ErrorCode::InvalidRequest);

    let sealed = Uuid::new_v4();
    push(sealed, seal, remote, true);
    push(sealed, next, seal, true);
    assert!(refs.withdraw_numbered(sealed, seal, why).unwrap());
    assert_eq!(waiting(sealed), 0);
    assert!(refs.left_aside(sealed, seal) && refs.left_aside(sealed, next));

    let merged = Uuid::new_v4();
    push(merged, seal, remote, true);
    push(merged, merge, seal, false);
    assert!(!refs.withdraw_numbered(merged, merge, why).unwrap());
    assert!(!refs.withdraw_numbered(merged, seal, why).unwrap());
    assert_eq!(waiting(merged), 2, "an edit made offline was dropped");

    // A merge beside what it brings in: a seal goes with it, and an edit made offline waits.
    for (journaled, left) in [(true, 0), (false, 1)] {
        let beside = Uuid::new_v4();
        push(beside, seal, remote, journaled);
        push(beside, merge, next, true);
        assert!(refs.withdraw_numbered(beside, merge, why).unwrap());
        assert_eq!(waiting(beside), left);
    }

    // One rejected is taken back, though a merge that holds it waits, until it is sealed again.
    let left = Uuid::new_v4();
    push(left, before, remote, true);
    push(left, merge_of_before, next, true);
    refs.withdraw(left, before, Some(remote)).unwrap();
    assert!(refs.taken_back(before) && refs.left_aside(left, before));
    assert_eq!(
        refs.head(left),
        Some(merge_of_before),
        "the merge that holds it waits"
    );
    // The merge rejected too, the head goes back on neither.
    refs.withdraw(left, merge_of_before, Some(before)).unwrap();
    assert!(refs.taken_back(merge_of_before));
    assert_eq!(
        refs.head(left),
        None,
        "this device knows no head of the server's"
    );
    push(left, before, remote, true);
    assert!(!refs.taken_back(before));
}
