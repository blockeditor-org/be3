use super::*;

/// What is had again goes alone. What nothing else holds stays as it is, under whatever is written
/// since, and closes its block; or the scope, where that is what judges every block.
#[test]
fn a_row_that_does_not_read_costs_no_more_than_what_it_is_of() {
    let db = RefsDb::memory();
    let block = Uuid::new_v4();
    let organization = Uuid::new_v4();
    let scope = |server: &str| Scope {
        server: server.to_owned(),
        account: Uuid::new_v4(),
        organization,
    };
    let damaged = |table: Table, block: Uuid| Row {
        table,
        key: match table {
            Table::LogEntry | Table::NotAppended => row_key(&place_key(block, 0)),
            Table::Replaced => row_key(&ReplacedKey {
                block,
                before: CommitId::from_hash(Hash::of(b"before")),
            }),
            Table::Wrap => row_key(&WrapKey {
                key: block,
                wrapped_by: WrappedBy::Key(block),
            }),
            _ => row_key(&block),
        },
        value: Some(Vec::new()),
    };
    let own = || {
        outbox_row(
            1,
            &Op::Define(Defining {
                block,
                metadata: Vec::new(),
                references: Vec::new(),
                from: None,
            }),
        )
    };
    // The scope opened again with `rows` in it: it, and the values it then keeps of `table`.
    let opened = |server: &str, rows: Vec<Row>, table: Table| {
        let scope = scope(server);
        db.backend.write(&scope, rows).unwrap();
        let refs = db.scope(scope.clone())?;
        let kept = db.backend.load(&scope).unwrap().into_iter();
        let kept: Vec<_> = kept.filter(|row| row.table == table).collect();
        Ok::<_, StoreError>((refs, kept))
    };

    for table in [
        Table::Key,
        Table::Wrap,
        Table::LogEntry,
        Table::Head,
        Table::Remote,
        Table::Held,
        Table::NameCards,
    ] {
        let (refs, kept) = opened("server", vec![damaged(table, block)], table).unwrap();
        assert!(kept.is_empty(), "{table:?} is had again");
        assert_eq!(refs.unread(block), None, "{table:?}");
    }

    let table = Table::LogRedactions;
    let (refs, kept) = opened("server", vec![damaged(table, block)], table).unwrap();
    assert_eq!(kept, [redactions_row(block, 0)], "all are asked for again");
    assert_eq!(refs.log_redactions(block), Some(0));

    let closes = |server: &str, rows: Vec<Row>, table: Table| {
        let (refs, kept) = opened(server, rows, table).unwrap();
        assert_eq!(kept, [damaged(table, block)], "{table:?} stays");
        assert_eq!(refs.unread(block), Some(Misread::Damaged), "{table:?}");
        assert!(refs.keeps_edits(block) && refs.holds_unread(block).is_some());
        let kept = damaged(table, block);
        let over = Row {
            value: Some(vec![1]),
            ..kept.clone()
        };
        let written = refs.write(vec![over, kept.goes()]);
        let said_again = table == Table::Remote && !server.is_empty();
        assert_eq!(written.is_ok(), said_again, "{table:?}");
        refs.forget(&HashSet::from([block])).unwrap();
        let kept = db.backend.load(&refs.scope).unwrap();
        assert!(kept.contains(&damaged(table, block)), "{table:?} stays");
        refs
    };
    for table in [Table::Head, Table::Remote, Table::Held] {
        closes("server", vec![damaged(table, block), own()], table);
        closes("", vec![damaged(table, block)], table);
    }
    for table in [Table::LogEntry, Table::Summary] {
        closes("", vec![damaged(table, block)], table);
    }
    for table in [
        Table::Unsent,
        Table::Unmade,
        Table::NotAppended,
        Table::LogHead,
        Table::LogForks,
        Table::Replaced,
    ] {
        closes("server", vec![damaged(table, block)], table);
    }
    for table in [Table::Awaited, Table::Unsure] {
        let refs = closes("server", vec![damaged(table, block)], table);
        assert_eq!(refs.unsure(), [block], "its log is read before it is used");
        let error = opened("server", vec![damaged(table, organization)], table)
            .err()
            .expect("the organization's own log judges every other");
        assert!(!error.is_newer());
    }

    for table in [Table::Key, Table::Wrap] {
        let (refs, kept) = opened("", vec![damaged(table, block)], table).unwrap();
        assert_eq!(kept, [damaged(table, block)], "nothing else has {table:?}");
        assert_eq!(refs.unread_keys(), Some(Misread::Damaged));
    }

    for table in [Table::Signers, Table::Contacts, Table::Session] {
        assert!(opened("server", vec![damaged(table, block)], table).is_err());
    }
}
