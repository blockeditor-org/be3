use super::*;

/// A block whose edits set aside are damaged stays as it is as this account may no longer write it:
/// setting its waiting commit aside would let go of that where nothing else has it.
#[test]
fn edits_are_not_set_aside_over_damaged_ones() {
    let db = RefsDb::memory();
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let block = Uuid::new_v4();
    let unsent = Row {
        table: Table::Unsent,
        key: row_key(&block),
        value: Some(Vec::new()),
    };
    let waiting = Op::Publish(Pending {
        block,
        commit: CommitId::from_hash(Hash::of(b"made")),
        expected: None,
        parents: Vec::new(),
        chunks: Vec::new(),
        time: 0,
        pinned: false,
        whole: false,
        references: Vec::new(),
        metadata: Vec::new(),
        journals: Default::default(),
    });
    let kept = vec![unsent.clone(), outbox_row(1, &waiting)];
    db.backend.write(&scope, kept.clone()).unwrap();

    let refs = db.scope(scope.clone()).unwrap();
    assert!(!refs.move_to_unsent(block, 0, None).unwrap());
    assert!(refs.discard_unsent(block).unwrap().is_none());
    assert_eq!(refs.counts().operations, 1);

    // Nothing of a write that puts what waits where the damaged row is stands either.
    let moved = vec![
        gone_row(Table::Outbox, &1_u64),
        Row {
            value: Some(vec![1]),
            ..unsent.clone()
        },
        outbox_row(2, &waiting),
    ];
    assert!(matches!(refs.write(moved), Err(StoreError::Corrupt)));
    drop(refs);
    let left = db.backend.load(&scope).unwrap();
    assert_eq!(left.len(), kept.len());
    assert!(kept.iter().all(|row| left.contains(row)), "{left:?}");
}
