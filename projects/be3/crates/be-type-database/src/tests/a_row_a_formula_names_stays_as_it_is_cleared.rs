use super::*;

/// The blank rows that a cleared cell leaves at the end go, but not one that a formula names.
#[test]
fn a_row_a_formula_names_stays_as_it_is_cleared() {
    let (name, add) = Database::add_field("Name", DatabaseFieldType::String);
    let cell = |text: &str| Some(DatabaseValue::String(text.to_owned()).into());
    let mut table = edited(&DatabaseContent::default(), [add]);
    for (row, text) in ["a", "b", "c", "d"].into_iter().enumerate() {
        table.apply(&Database::set_cell(
            &table,
            Made::default(),
            row,
            name,
            cell(text),
        ));
    }
    let left = |table: &DatabaseContent, others_refer: bool| {
        let cells = [(1, name, None), (2, name, None), (3, name, None)];
        let clear = Database::set_cells(table, Made::default(), cells, others_refer);
        edited(table, [clear]).root().rows.len()
    };
    assert_eq!(left(&table, false), 1);
    assert_eq!(left(&table, true), 4, "another table may name any of them");

    let third = table.root().rows[2].id.as_uuid();
    let names = formula_of(name, third);
    let set = Some(DatabaseValue::Formula(names.clone()).into());
    let by_cell = Database::set_cell(&table, Made::default(), 0, name, set);
    assert_eq!(left(&edited(&table, [by_cell]), false), 3);
    let by_field = SchemaField::set_formula(name, Some(names));
    assert_eq!(left(&edited(&table, [by_field]), false), 3);
}
