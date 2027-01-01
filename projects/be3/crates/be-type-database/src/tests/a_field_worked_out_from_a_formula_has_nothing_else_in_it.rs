use super::*;

#[test]
fn a_field_worked_out_from_a_formula_has_nothing_else_in_it() {
    let (count, add) = Database::add_field("Count", DatabaseFieldType::Number);
    let one = DatabaseValue::Number(1.0);
    let default = SchemaField::set_default(count, Some(one.clone()));
    let (row, add_row) = Database::add_row(Made::default(), [(count, one)]);
    let table = edited(&DatabaseContent::default(), [add, default, add_row]);

    let formula = formula_of(count, row.as_uuid());
    let worked_out = Database::work_out_field(&table, count, Some(formula.clone()));
    let table = edited(&table, [worked_out]);
    assert_eq!(table.root().fields()[0].formula, Some(formula));
    assert_eq!(table.root().rows[0].value(count), None);
    assert!(
        defaults(&table.root().fields()).is_empty(),
        "a new row is worked out too"
    );

    let own = Database::work_out_field(&table, count, None);
    let table = edited(&table, [own]);
    assert_eq!(table.root().fields()[0].formula, None);
    assert_eq!(defaults(&table.root().fields()).len(), 1);
}
