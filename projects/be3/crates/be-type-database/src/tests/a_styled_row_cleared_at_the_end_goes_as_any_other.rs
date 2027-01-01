use super::*;
use crate::style::StylePart;

#[test]
fn a_styled_row_cleared_at_the_end_goes_as_any_other() {
    let (name, add_name) = Database::add_field("Name", DatabaseFieldType::String);
    let text = || DatabaseValue::String("Rent".into());
    let (_, add_first) = Database::add_row(Made::default(), [(name, text())]);
    let (last, add_last) = Database::add_row(Made::default(), [(name, text())]);
    let mut table = edited(&DatabaseContent::default(), [add_name, add_first, add_last]);
    let root = table.root();
    let bold = [StylePart::Bold(true)];
    let held = root.rows.get(last).unwrap();
    table.apply(&held.set_style(last, &root.fields()[0], bold));

    table.apply(&Database::set_cell(&table, Made::default(), 1, name, None));
    assert_eq!(table.root().rows.len(), 1);
}
