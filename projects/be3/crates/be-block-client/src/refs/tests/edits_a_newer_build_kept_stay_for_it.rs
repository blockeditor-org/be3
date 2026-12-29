use super::*;

/// Edits a newer build kept are no loss: they stay as they are and their block says to update.
/// Those set aside, by any build, stay where they do not read and hold nothing up: what is set
/// aside since is kept beside them.
#[test]
fn edits_a_newer_build_kept_stay_for_it() {
    let db = RefsDb::memory();
    let block = Uuid::new_v4();
    let scope = || Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let kept = |table: Table, value: Vec<u8>| Row {
        table,
        key: match table {
            Table::OpenEdits | Table::JournalBase => row_key(&block),
            _ => row_key(&place_key(block, 4)),
        },
        value: Some(value),
    };
    let formed = |form: u64, value: Vec<u8>| encode(&InForm { form, value });
    for table in [
        Table::OpenEdits,
        Table::OpenEdit,
        Table::JournalBase,
        Table::JournalEntry,
    ] {
        let scope = scope();
        let newer = kept(table, formed(EDITS_FORM + 1, vec![1]));
        db.backend.write(&scope, vec![newer.clone()]).unwrap();
        let refs = db.scope(scope.clone()).unwrap();
        assert_eq!(refs.unread(block), Some(Misread::Newer), "{table:?}");
        assert!(!refs.edits_damaged(block) && refs.all_edits_damaged().is_empty());
        assert!(!refs.let_damaged_edits_go(block, &[]).unwrap());
        assert_eq!(db.backend.load(&scope).unwrap(), [newer]);
    }

    for unread in [
        formed(EDITS_FORM + 1, vec![1]),
        formed(EDITS_FORM, vec![0xff]),
    ] {
        let scope = scope();
        let unread = kept(Table::SetAside, unread);
        db.backend.write(&scope, vec![unread.clone()]).unwrap();
        let set_aside = |edit: u8| {
            let refs = db.scope(scope.clone()).unwrap();
            assert_eq!(refs.unread(block), None);
            assert!(refs.keeps_edits(block), "the parts they name stay");
            refs.keep_open_edits(
                block,
                OpenEdits::default(),
                vec![(1, vec![edit])],
                Vec::new(),
                true,
            )
            .unwrap();
            refs.set_aside(block).unwrap();
        };
        set_aside(1);
        set_aside(2);
        let refs = db.scope(scope.clone()).unwrap();
        let [(_, aside)] = &refs.set_aside_edits()[..] else {
            panic!("one block has edits set aside");
        };
        let edits = aside.values().map(|aside| {
            let kept = aside.kept.as_ref().expect("they have not read");
            kept.edits[&1].clone()
        });
        assert_eq!(edits.collect::<Vec<_>>(), [vec![1], vec![2]]);
        assert!(db.backend.load(&scope).unwrap().contains(&unread));
    }
}
