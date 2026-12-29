use super::*;

/// Edits no commit holds yet are of formats any update may change. One that does not read closes
/// nothing: its block is opened to say so, and what a replica would be given again goes with it. A
/// journal goes only where it does not read itself, and another block's edits stay.
#[test]
fn edits_that_do_not_read_go_as_their_block_opens_and_no_others() {
    let db = RefsDb::memory();
    let (block, other) = (Uuid::new_v4(), Uuid::new_v4());
    let tables = [
        Table::OpenEdits,
        Table::OpenEdit,
        Table::JournalBase,
        Table::JournalEntry,
    ];
    let rows = |block: Uuid| {
        let head = Journaled::empty(Hash::of(b"tag"), be_block_commit::Run::first(block)).head;
        let entry = JournalEntry {
            sequence: 1,
            origin: 7,
            counter: 1,
            base: 0,
            floor: 0,
            received: None,
            payload: vec![1],
        };
        vec![
            row(Table::OpenEdits, &block, &OpenEdits::default()),
            row(Table::OpenEdit, &place_key(block, 1), &vec![1_u8]),
            base_row(block, &head),
            row(Table::JournalEntry, &place_key(block, 1), &entry),
        ]
    };
    for damaged in tables {
        let scope = Scope {
            server: "server".to_owned(),
            account: Uuid::new_v4(),
            organization: Uuid::new_v4(),
        };
        let mut kept = rows(block);
        for row in &mut kept {
            if row.table == damaged {
                row.value = Some(vec![EDITS_FORM, 0xff]);
            }
        }
        kept.extend(rows(other));
        db.backend.write(&scope, kept).unwrap();

        let refs = db.scope(scope.clone()).unwrap();
        assert_eq!(refs.unread(block), None);
        assert!(refs.is_unsealed_here(block), "{damaged:?}: it is opened");
        assert_eq!(refs.unsealed_here().len(), 2);
        assert!(!refs.let_unread_edits_go(other).unwrap());
        assert!(refs.let_unread_edits_go(block).unwrap());
        assert!(!refs.let_unread_edits_go(block).unwrap(), "told once");
        assert!(refs.open_edits(block).is_none());
        assert!(refs.open_edits(other).is_some());
        drop(refs);

        let left = db.backend.load(&scope).unwrap();
        let of = |block: Uuid| {
            let left = left.iter().filter(|row| row.block().unwrap() == block);
            left.map(|row| row.table).collect::<Vec<_>>()
        };
        assert_eq!(of(other).len(), tables.len());
        let journal = [Table::JournalBase, Table::JournalEntry];
        match journal.contains(&damaged) {
            true => assert!(of(block).is_empty(), "{damaged:?}"),
            false => assert_eq!(of(block), journal, "{damaged:?}"),
        }
    }
}
