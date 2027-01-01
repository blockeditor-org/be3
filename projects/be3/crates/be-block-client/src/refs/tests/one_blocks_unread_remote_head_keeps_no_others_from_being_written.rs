use super::*;

/// The heads a server answers with are written together: one block's that does not read, which
/// closes the block for what waits of it, holds up none of the others.
#[test]
fn one_blocks_unread_remote_head_keeps_no_others_from_being_written() {
    let db = RefsDb::memory();
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let (closed, other) = (Uuid::new_v4(), Uuid::new_v4());
    let damaged = Row {
        table: Table::Remote,
        key: row_key(&closed),
        value: Some(Vec::new()),
    };
    let waiting = Op::Define(Defining {
        block: closed,
        metadata: Vec::new(),
        references: Vec::new(),
        from: None,
    });
    let kept = vec![damaged.clone(), outbox_row(1, &waiting)];
    db.backend.write(&scope, kept).unwrap();

    let refs = db.scope(scope.clone()).unwrap();
    let head = CommitId::from_hash(Hash::of(b"head"));
    let summary = |id| BlockSummary {
        id,
        content_type: Uuid::from_u128(0x11_11),
        access: be_block_graph::Access::Edit,
        author: None,
        parent: Some(BlockParent::Root),
        head: Some(head),
        metadata: Vec::new(),
        version: None,
        key: None,
        scope: None,
        changed: 1,
        entry: None,
        held: false,
        unplaced: None,
        opens_inside: false,
        sets_access: false,
        size: 0,
        tree_size: 0,
        owner_only: false,
    };
    (refs.observe(&[summary(closed), summary(other)], |_, _| false)).unwrap();
    assert_eq!(refs.unread(closed), Some(Misread::Damaged));
    drop(refs);

    let left = db.backend.load(&scope).unwrap();
    assert!(left.contains(&damaged), "it stays");
    assert!(left.contains(&row!(Table::Remote, &other, &head)));
}
