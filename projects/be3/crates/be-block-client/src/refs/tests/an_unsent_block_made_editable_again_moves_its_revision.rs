use be_block_commit::CommitId;
use be_block_protocol::BlockSummary;
use be_lib_parts::Hash;
use uuid::Uuid;

use super::*;

/// A block set aside as this account lost access to it, whose summary then says it may edit it
/// again, moves `unsent_revision` though nothing more is set aside: the unsent list offers to
/// restore it (`UnsentBlock::access`) only once the host reads it again. Its kept edits
/// changing, going aside or being dropped move it too; forgetting it does nothing, as a block set
/// aside is not forgotten.
#[test]
fn an_unsent_block_made_editable_again_moves_its_revision() {
    let path = std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4()));
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let refs = RefsDb::open(&path).unwrap().scope(scope).unwrap();
    let block = Uuid::new_v4();
    let summary = |access, changed| BlockSummary {
        id: block,
        content_type: Uuid::from_u128(0x11_11),
        access,
        author: None,
        parent: Some(be_block_graph::BlockParent::Root),
        head: None,
        metadata: Vec::new(),
        version: None,
        key: None,
        scope: None,
        changed,
        entry: None,
        held: false,
        unplaced: None,
        opens_inside: false,
        sets_access: false,
        size: 0,
        tree_size: 0,
        owner_only: false,
    };
    refs.note(&[summary(be_block_graph::Access::View, 1)])
        .unwrap();
    let remote = CommitId::from_hash(Hash::of(b"remote"));
    refs.set_remote(block, remote, |_, _| false).unwrap();
    refs.push_publish(Pending {
        block,
        commit: CommitId::from_hash(Hash::of(b"made")),
        expected: Some(remote),
        parents: vec![remote],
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
    .unwrap();
    assert!(refs.move_to_unsent(block, 0, None).unwrap());
    let set_aside = refs.counts().unsent_revision;

    refs.note(&[summary(be_block_graph::Access::View, 2)])
        .unwrap();
    assert_eq!(
        refs.counts().unsent_revision,
        set_aside,
        "a summary that says nothing new of it leaves it"
    );
    refs.note(&[summary(be_block_graph::Access::Edit, 3)])
        .unwrap();
    let editable = refs.counts().unsent_revision;
    assert_ne!(editable, set_aside, "it may be edited again");

    refs.keep_open_edits(block, OpenEdits::default(), Vec::new(), Vec::new(), true)
        .unwrap();
    let kept = refs.counts().unsent_revision;
    assert_ne!(kept, editable, "it keeps edits");
    refs.set_aside(block).unwrap();
    let aside = refs.counts().unsent_revision;
    assert_ne!(aside, kept, "its kept edits went aside");

    refs.keep_open_edits(block, OpenEdits::default(), Vec::new(), Vec::new(), true)
        .unwrap();
    let kept = refs.counts().unsent_revision;
    refs.drop_local_edits(block).unwrap();
    let dropped = refs.counts().unsent_revision;
    assert_ne!(dropped, kept, "its kept edits were dropped");

    // Forgetting keeps a block set aside, its summary and kept edits with it.
    assert_eq!(refs.forget(&[block].into_iter().collect()).unwrap(), 0);
    assert!(refs.summary(block).is_some(), "still known");
    assert_eq!(
        refs.counts().unsent_revision,
        dropped,
        "nothing of it changed"
    );
}
