use super::*;
use crate::style::{CellStyle, NumberFormat, NumberKind, StylePart};

#[test]
fn two_people_who_style_one_cell_at_once_both_have_what_they_set() {
    let (cost, add_cost) = Database::add_field("Cost", DatabaseFieldType::Number);
    let (row, add_row) = Database::add_row(Made::default(), [(cost, DatabaseValue::Number(0.5))]);
    let base = edited(&DatabaseContent::default(), [add_cost, add_row]);
    let percent = NumberFormat {
        kind: NumberKind::Percent,
        ..NumberFormat::default()
    };
    let styled = |part: StylePart| {
        let table = base.root();
        let held = table.rows.get(row).unwrap();
        edited(&base, [held.set_style(row, &table.fields()[0], [part])])
    };
    let ours = styled(StylePart::Bold(true));
    let theirs = styled(StylePart::Number(percent.clone()));

    let (merged, conflicts) = merged(&base, &ours, &theirs);
    assert_eq!(conflicts, 0);
    let table = merged.root();
    assert_eq!(
        table.rows.get(row).unwrap().style(&table.fields()[0]),
        CellStyle {
            bold: true,
            number: percent,
            ..CellStyle::default()
        }
    );
}
