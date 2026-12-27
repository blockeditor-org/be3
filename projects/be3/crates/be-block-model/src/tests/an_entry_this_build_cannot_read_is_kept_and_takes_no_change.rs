use be_wasm_schema::Schema;

use uuid::Uuid;

use super::*;
use crate::{BlockRef, Locked};

#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Cell {
    Number(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerCell {
    Number(u32),
    Linked(BlockRef),
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Cells {
    rows: List<CellRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct CellRow {
    cells: Map<u32, Cell>,
    name: String,
    #[schema(unknown)]
    unread: bool,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerCells {
    rows: List<NewerCellRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerCellRow {
    cells: Map<u32, NewerCell>,
    name: String,
}

/// An entry of a map whose value only a newer build reads is none of the entries, is told apart
/// from one that is missing, and is neither replaced nor removed, while the rest of the object
/// changes as ever and the object goes as a whole.
#[test]
fn an_entry_this_build_cannot_read_is_kept_and_takes_no_change() {
    let (row, block) = (ObjectId::new(), Uuid::from_u128(7));
    let newer = |name: &str, first| {
        Document::new(&NewerCells {
            rows: List::with_ids([(
                row,
                NewerCellRow {
                    cells: [
                        (1, NewerCell::Number(first)),
                        (2, NewerCell::Linked(block.into())),
                    ]
                    .into_iter()
                    .collect(),
                    name: name.to_owned(),
                },
            )]),
        })
    };
    let mut older =
        Document::<Cells>::from_bytes(&newer("one", 3).to_bytes()).expect("the bytes decode");
    let cells = older.field(row, CellRow::CELLS);
    assert_eq!(cells.iter().collect::<Vec<_>>(), [(&1, &Cell::Number(3))]);
    assert_eq!(cells.unread().collect::<Vec<_>>(), [&2]);
    assert!(cells.is_unread(&2) && !cells.is_unread(&1) && !cells.is_unread(&3));
    assert!(!older.root().rows[0].unread, "only the entry is locked");

    assert!(
        older.locks_in(block),
        "the entry names it whatever an edit asks"
    );
    assert!(!older.locks_in(Uuid::from_u128(8)));

    for value in [Some(&Cell::Number(9)), None] {
        let edit = CellRow::CELLS.put(row, &2, value).into();
        assert_eq!(older.locked(&edit), Locked::All);
        assert!(older.step(&edit).is_none());
        let held = older.clone();
        older.apply(&edit);
        assert_eq!(older, held);
    }

    let edit = Edit(vec![
        CellRow::CELLS.put(row, &1, Some(&Cell::Number(4))),
        CellRow::NAME.set(row, &"two".to_owned()),
    ]);
    assert_eq!(older.locked(&edit), Locked::Nothing);
    older.apply(&edit);
    assert_eq!(older.to_bytes(), newer("two", 4).to_bytes());

    // A copy of the row holds it too.
    let copy = older.read::<CellRow>(row).expect("the row is there");
    let (copied, insert) = Cells::ROWS.insert(ObjectId::ROOT, Anchor::End, &copy);
    older.apply(&insert.into());
    assert!(older.field(copied, CellRow::CELLS).is_unread(&2));

    older.apply(&Change::remove(row).into());
    assert_eq!(older.ids(ObjectId::ROOT, Cells::ROWS), [copied]);
}
