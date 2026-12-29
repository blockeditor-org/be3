use be_block_commit::CommitId;
use be_lib_parts::Hash;
use uuid::Uuid;

use super::*;

/// A commit set aside onto a block already among the unsent ones leaves how many blocks are
/// unsent as it was, but moves `unsent_revision`: a host reading the list again only on the count
/// would never show the commit.
#[test]
fn more_set_aside_onto_an_unsent_block_moves_its_revision() {
    let path = std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4()));
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let refs = RefsDb::open(&path).unwrap().scope(scope).unwrap();
    let block = Uuid::new_v4();
    let remote = CommitId::from_hash(Hash::of(b"remote"));
    refs.set_remote(block, remote, |_, _| false).unwrap();
    let publish = |commit: CommitId, on: CommitId| Pending {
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
        journals: Default::default(),
    };
    let first = CommitId::from_hash(Hash::of(b"first"));
    refs.push_publish(publish(first, remote)).unwrap();
    assert!(refs.move_to_unsent(block, 0, None).unwrap());
    let set_aside = refs.counts();
    assert_eq!(set_aside.unsent, 1);

    let second = CommitId::from_hash(Hash::of(b"second"));
    refs.push_publish(publish(second, first)).unwrap();
    assert!(refs.move_to_unsent(block, 0, None).unwrap());
    let more = refs.counts();
    assert_eq!(more.unsent, 1, "still the one block");
    assert_ne!(
        more.unsent_revision, set_aside.unsent_revision,
        "what is set aside of it changed"
    );

    let goes = refs.goes(block, None);
    assert_eq!(goes.len(), 1, "set aside");
    refs.discard(&goes, &[]).unwrap();
    assert_ne!(refs.counts().unsent_revision, more.unsent_revision);
}
