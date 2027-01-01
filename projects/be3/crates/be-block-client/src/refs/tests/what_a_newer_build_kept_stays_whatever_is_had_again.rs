use super::*;

/// What can be had again is not kept over what a newer build kept of it: that stays, and this build
/// holds what it asked for in memory.
#[test]
fn what_a_newer_build_kept_stays_whatever_is_had_again() {
    let db = RefsDb::memory();
    let block = Uuid::new_v4();
    let organization = Uuid::new_v4();
    let newer = |table: Table, key: Vec<u8>| Row {
        table,
        key,
        value: Some(vec![0xff]),
    };
    let opened = |kept: &[Row]| {
        let scope = Scope {
            server: "server".to_owned(),
            account: Uuid::new_v4(),
            organization,
        };
        db.backend.write(&scope, kept.to_vec()).unwrap();
        db.scope(scope).unwrap()
    };
    let head = CommitId::from_hash(Hash::of(b"head"));

    for table in [
        Table::Key,
        Table::NameCards,
        Table::LogRedactions,
        Table::Head,
        Table::Remote,
        Table::Announcement,
    ] {
        let key = match table {
            Table::Announcement => row_key(&AnnouncementKey {
                block,
                key: "said".to_owned(),
            }),
            _ => row_key(&block),
        };
        let kept = [newer(table, key)];
        let refs = opened(&kept);
        assert_eq!(refs.unread(block), None, "{table:?}");
        assert!(!refs.holds_unsent_notices(), "it is no loss");
        refs.set_remote(block, head, |_, _| false).unwrap();
        refs.write(vec![redactions_row(block, 4), gone_row(table, &block)])
            .unwrap();
        let left = db.backend.load(&refs.scope).unwrap();
        assert!(left.contains(&kept[0]), "{table:?} stays");
    }

    // Its listings stay as one, or it would hear nothing of what this build was told since.
    let listing = row!(
        Table::Listing,
        &Listing::Children(BlockParent::Root),
        &4_u64,
    );
    let kept = [newer(Table::Summary, row_key(&block)), listing.clone()];
    let refs = opened(&kept);
    let root = Listing::Children(BlockParent::Root);
    assert!(refs.listing(&root).is_none(), "it is asked for again");
    refs.listed(root, &[], 9).unwrap();
    assert!(refs.listing(&root).is_some());
    refs.forget(&HashSet::from([block])).unwrap();
    let left = db.backend.load(&refs.scope).unwrap();
    assert_eq!(left.len(), kept.len());
    assert!(kept.iter().all(|row| left.contains(row)), "{left:?}");

    // So they do for a block that is closed, as long as the server has it.
    let damaged = Row {
        value: Some(Vec::new()),
        ..newer(Table::Head, row_key(&block))
    };
    let waiting = Op::Define(Defining {
        block,
        metadata: Vec::new(),
        references: Vec::new(),
        from: None,
    });
    let refs = opened(&[&kept[..], &[damaged, outbox_row(1, &waiting)]].concat());
    assert_eq!(refs.unread(block), Some(Misread::Newer));
    assert!(refs.listing(&root).is_none(), "it is asked for again");
}
