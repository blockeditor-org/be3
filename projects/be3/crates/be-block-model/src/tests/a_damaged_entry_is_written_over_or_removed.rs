use super::*;

/// A damaged entry holds nothing to lose, so it is written over and removed as any.
#[test]
fn a_damaged_entry_is_written_over_or_removed() {
    let damaged = held([(2, NewerCell::Word(vec![0xff]))]);
    let row = damaged.ids(ObjectId::ROOT, Cells::ROWS)[0];
    let cells = damaged.field(row, CellRow::CELLS);
    assert_eq!(cells.misread(&2), Some(Misread::Damaged));
    for value in [Some(&Cell::Number(9)), None] {
        let mut document = damaged.clone();
        document.apply(&CellRow::CELLS.put(row, &2, value).into());
        let cells = document.field(row, CellRow::CELLS);
        assert_eq!(cells.misread(&2), None);
        assert_eq!(cells.get(&2), value);
    }
}
