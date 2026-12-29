use super::*;

/// Damaged edits that no commit holds yet close their block and stay, until the person lets go of
/// them: then those that stand on them go too, and the others stay.
#[test]
fn damaged_edits_close_their_block_until_they_are_let_go_with_what_stands_on_them() {
    let db = RefsDb::memory();
    let (block, other) = (Uuid::new_v4(), Uuid::new_v4());
    let rows = |block: Uuid| {
        let mut head = Journaled::empty(Hash::of(b"tag"), be_block_commit::Run::first(block)).head;
        head.order.sequence = 3;
        let entry = |sequence: u64| JournalEntry {
            sequence,
            origin: 7,
            counter: sequence,
            base: 0,
            floor: 0,
            received: None,
            payload: vec![1],
        };
        let places = |at: u64| place_key(block, at);
        let edits = (1..4).map(|at| row(Table::OpenEdit, &places(at), &vec![1_u8]));
        let entries = (1..4).map(|at| row(Table::JournalEntry, &places(at), &entry(at)));
        let carried = OpenEdits {
            carried: vec![vec![1], vec![2]],
            ..OpenEdits::default()
        };
        let mut rows = vec![
            row(Table::OpenEdits, &block, &carried),
            base_row(block, &head),
        ];
        rows.extend(edits.chain(entries));
        rows
    };
    // What is damaged, and what then stays of the open edits, of what they were carried onto (the
    // first standing for one of them, the second for three), and of the journal.
    let cases = [
        (Table::OpenEdits, None, None, Some(3)),
        (Table::OpenEdit, Some(1), Some((0, 0)), Some(3)),
        (Table::OpenEdit, Some(2), Some((1, 1)), Some(3)),
        (Table::OpenEdit, Some(3), Some((1, 1)), Some(3)),
        (Table::JournalBase, None, None, None),
        (Table::JournalEntry, Some(1), None, Some(0)),
        (Table::JournalEntry, Some(3), None, Some(2)),
    ];
    for (table, at, open, journal) in cases {
        let what = format!("{table:?} {at:?}");
        let scope = Scope {
            server: "server".to_owned(),
            account: Uuid::new_v4(),
            organization: Uuid::new_v4(),
        };
        let mut kept = rows(block);
        for row in &mut kept {
            let place = || row.key::<PlaceKey>().unwrap().place;
            if row.table == table && at.is_none_or(|at| place() == at) {
                row.value = Some(Vec::new());
            }
        }
        let others = rows(other);
        kept.extend(others.clone());
        db.backend.write(&scope, kept.clone()).unwrap();

        for _ in 0..2 {
            let refs = db.scope(scope.clone()).unwrap();
            assert_eq!(refs.unread(block), Some(Misread::Damaged), "{what}");
            assert!(refs.edits_damaged(block) && !refs.edits_damaged(other));
            assert_eq!(refs.unsealed_here(), [other], "{what}: it is not opened");
            let left = db.backend.load(&scope).unwrap();
            assert!(
                kept.iter().all(|row| left.contains(row)),
                "{what}: all stays"
            );
        }

        let refs = db.scope(scope.clone()).unwrap();
        assert!(!refs.let_damaged_edits_go(other, &[1, 3]).unwrap());
        assert!(refs.let_damaged_edits_go(block, &[1, 3]).unwrap());
        assert!(!refs.let_damaged_edits_go(block, &[1, 3]).unwrap());
        assert_eq!(refs.unread(block), None, "{what}");
        drop(refs);

        let refs = db.scope(scope.clone()).unwrap();
        assert_eq!(refs.unread(block), None, "{what}");
        let left = refs.open_edits(block);
        let left = left.map(|kept| (kept.edits.len(), kept.carried.len()));
        assert_eq!(left, open, "{what}");
        {
            let state = refs.state.lock().unwrap();
            let left = state.journals.get(&block);
            let numbers = |journal: &Journaled| {
                assert_eq!(
                    journal.head.order.sequence,
                    journal.entries.len() as u64,
                    "{what}: the next is numbered after what is left"
                );
                journal.entries.len()
            };
            assert_eq!(left.map(numbers), journal, "{what}");
        }
        let left = db.backend.load(&scope).unwrap();
        assert!(
            others.iter().all(|row| left.contains(row)),
            "{what}: another block's stay"
        );
    }
}
