use super::*;

#[test]
fn totals_stand_below_the_columns() {
    let kinds = [
        ("Item", DatabaseFieldType::String),
        ("Cost", DatabaseFieldType::Number),
    ];
    let (mut harness, fields) = table(&kinds);
    let edit = SchemaField::set_style(fields[1], &StylePart::Number(currency("EUR")));
    harness.edit::<DatabaseContent>(None, &edit);
    let rows: [&[&str]; 3] = [&["Rent", "1200"], &["Food", "450"], &["Refund", "-30"]];
    fill(&mut harness, &fields, &rows);
    let totals = |harness: &BeuiTest<TableRoot>| {
        let total = |field: &Uuid| harness.label(&format!("database-view.total.{field}"));
        fields.iter().map(total).collect::<Vec<_>>()
    };
    harness.click(format!("database-view.column-menu.{}", fields[1]));
    harness.run();
    harness.click("database-view.column.totals");
    harness.run();
    assert_eq!(totals(&harness), ["3", "€1,620.00"]);

    harness.click(format!("database-view.total.{}", fields[1]));
    harness.run();
    harness.snapshot_looks("what_stands_below_a_column");
    harness.click("database-view.total.average");
    harness.run();
    assert_eq!(totals(&harness), ["3", "€540.00"]);
    enter(&mut harness, 2, fields[1], "0");
    assert_eq!(totals(&harness), ["3", "€550.00"]);

    enter(&mut harness, 2, fields[1], "=1/0");
    assert_eq!(totals(&harness), ["3", "#DIV/0"]);
    let wrong = harness.accessible_description(&format!("database-view.total-menu.{}", fields[1]));
    assert_eq!(wrong.as_deref(), Some("It divides by zero."));
    harness.click(format!("database-view.column-menu.{}", fields[0]));
    harness.run();
    harness.click("database-view.column.totals");
    harness.run();
    assert!(!harness.shown(&format!("database-view.total.{}", fields[1])));
}
