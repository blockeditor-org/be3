use super::*;

/// Damaged edits that no commit holds yet close their block and stay, until the person discards them:
/// then every edit of the block that no commit holds goes, and nothing of another block.
#[test]
fn damaged_edits_close_their_block_until_they_are_discarded_with_all_not_saved() {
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
        let edits = (1..4).map(|at| row!(Table::OpenEdit, &places(at), &vec![1_u8]));
        let entries = (1..4).map(|at| row!(Table::JournalEntry, &places(at), &entry(at)));
        let carried = OpenEdits {
            carried: vec![vec![1], vec![2]],
            ..OpenEdits::default()
        };
        let mut rows = vec![
            row!(Table::OpenEdits, &block, &carried),
            base_row(block, &head),
        ];
        rows.extend(edits.chain(entries));
        rows
    };
    let cases = [
        (Table::OpenEdits, None),
        (Table::OpenEdit, Some(1)),
        (Table::OpenEdit, Some(3)),
        (Table::JournalBase, None),
        (Table::JournalEntry, Some(1)),
        (Table::JournalEntry, Some(3)),
    ];
    for (table, at) in cases {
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
        let damaged = Some(Unsendable::Damaged);
        assert!(refs.goes(other, damaged).is_empty());
        refs.discard(&refs.goes(block, damaged), &[]).unwrap();
        assert!(refs.goes(block, damaged).is_empty());
        assert_eq!(refs.unread(block), None, "{what}");
        drop(refs);

        let refs = db.scope(scope.clone()).unwrap();
        assert_eq!(refs.unread(block), None, "{what}");
        assert_eq!(refs.unsealed_here(), [other], "{what}");
        let mut left = db.backend.load(&scope).unwrap();
        let mut others = others;
        left.sort_by_key(|row| (row.table.code(), row.key.clone()));
        others.sort_by_key(|row| (row.table.code(), row.key.clone()));
        assert_eq!(
            left, others,
            "{what}: nothing of it, and all of the other's"
        );
    }
}
