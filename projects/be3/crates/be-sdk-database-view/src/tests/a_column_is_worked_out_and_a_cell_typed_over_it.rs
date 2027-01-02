use super::*;

#[test]
fn a_column_is_worked_out_and_a_cell_typed_over_it() {
    let kinds = ["A", "B"].map(|name| (name, DatabaseFieldType::Number));
    let (mut harness, fields) = table(&kinds);
    fill(&mut harness, &fields, &[&["1"], &["2"], &["3"]]);
    enter(&mut harness, 0, fields[1], "=A + 1");
    let content = harness.content::<DatabaseContent>(None);
    let row = content.root().rows[0].clone();
    let Some(DatabaseValue::Formula(formula)) = row.value(fields[1]) else {
        panic!("the cell has no formula");
    };
    let edit = Database::work_out_field(&content, fields[1], Some(formula.clone()));
    harness.edit::<DatabaseContent>(None, &edit);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 3), "1|2\n2|3\n3|4");

    enter(&mut harness, 1, fields[1], "50");
    assert_eq!(shown(&mut harness, &fields, 3), "1|2\n2|50\n3|4");
    harness.click(format!("database-view.column-menu.{}", fields[1]));
    harness.run();
    harness.click("database-view.column.totals");
    harness.run();
    pick(&mut harness, 0, fields[0]);
    harness.snapshot_looks("a_cell_typed_over_its_columns_formula");
    enter(&mut harness, 0, fields[1], "=A * 2");
    assert_eq!(
        shown(&mut harness, &fields, 3),
        "1|2\n2|50\n3|6",
        "a formula typed is the column's"
    );
    enter(&mut harness, 2, fields[1], "=");
    assert_eq!(shown(&mut harness, &fields, 3), "1|2\n2|50\n3|6");
    harness.click(cell(1, fields[1]));
    harness.key(Key::Delete, Modifiers::NONE);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 3), "1|2\n2|4\n3|6");
    enter(&mut harness, 3, fields[0], "4");
    assert_eq!(shown(&mut harness, &fields, 4), "1|2\n2|4\n3|6\n4|8");
}
