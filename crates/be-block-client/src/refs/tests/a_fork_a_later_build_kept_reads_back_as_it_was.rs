use super::*;

/// A value only a later build knows: variant 9 of an open enum.
fn later<T: for<'any> be_wasm_schema::Decode<'any>>() -> T {
    let mut w = be_wasm_schema::Writer::new();
    w.empty(be_wasm_schema::Key::flagged(9, false, false));
    be_wasm_schema::decode(&w.into_bytes()).expect("an open enum keeps it")
}

/// A fork row naming where its head came from, and what it says, in ways only a later build
/// knows reads back as kept, and is written back unchanged.
#[test]
fn a_fork_a_later_build_kept_reads_back_as_it_was() {
    let head = KeptLogHead {
        size: 2,
        root: [1; 32],
        frontier: None,
    };
    let fork = LogFork {
        block: Uuid::from_u128(3),
        ours: head.clone(),
        theirs: head,
        prefix: None,
        proof: Vec::new(),
        from: later(),
        kind: later(),
        found: Some(4),
        holds: false,
    };
    assert!(matches!(fork.from, HeadFrom::Later(_)));
    assert!(matches!(fork.kind, ForkKind::Later(_)));
    let written = encode_schema(&fork);
    let read: LogFork = decode_schema(&written).expect("the row reads back");
    assert_eq!(read, fork);
    assert_eq!(encode_schema(&read), written);
}
