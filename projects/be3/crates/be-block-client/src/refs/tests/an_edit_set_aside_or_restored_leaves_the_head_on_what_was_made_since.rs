use be_block_commit::CommitId;
use be_block_protocol::ErrorCode;
use be_lib_parts::Hash;
use uuid::Uuid;

use super::*;

/// An edit is set aside with what goes on it alone: a commit made beside it stays in the outbox
/// and is the block's head, and stays its head as the edit is restored to wait beside it.
#[test]
fn an_edit_set_aside_or_restored_leaves_the_head_on_what_was_made_since() {
    let refs = RefsDb::memory()
        .scope(Scope {
            server: "server".to_owned(),
            account: Uuid::new_v4(),
            organization: Uuid::new_v4(),
        })
        .unwrap();
    let block = Uuid::new_v4();
    let named = |name: &str| CommitId::from_hash(Hash::of(name.as_bytes()));
    let (remote, beside, edit, on_it) = (
        named("remote"),
        named("beside"),
        named("edit"),
        named("on it"),
    );
    refs.set_remote(block, remote, |_, _| false).unwrap();
    let push = |commit, on| {
        let Pushed::Queued(sequence) = refs
            .push_publish(Pending {
                block,
                commit,
                expected: Some(on),
                parents: vec![on],
                chunks: Vec::new(),
                time: 0,
                pinned: false,
                whole: false,
                references: Vec::new(),
                metadata: Vec::new(),
                journal: None,
                journaled: false,
                numbered: Vec::new(),
            })
            .unwrap()
        else {
            panic!("queued");
        };
        sequence
    };
    push(beside, remote);
    let refused = push(edit, remote);
    push(on_it, edit);
    assert_eq!(refs.head(block), Some(on_it));

    let why = Aside::Refused(ErrorCode::InvalidRequest);
    assert!(refs.set_edit_aside(block, refused, 0, why).unwrap());
    let waiting = || {
        refs.pending_for(block, |ops| {
            ops.filter_map(|(_, op)| match op {
                Op::Publish(pending) => Some(pending.commit),
                _ => None,
            })
            .collect::<Vec<_>>()
        })
    };
    assert_eq!(waiting(), [beside]);
    assert_eq!(refs.head(block), Some(beside));
    assert!(refs.left_aside(block, on_it) && !refs.left_aside(block, beside));

    assert!(refs.restore_unsent(block).unwrap());
    assert_eq!(waiting(), [beside, edit, on_it]);
    assert_eq!(refs.head(block), Some(beside));
}
