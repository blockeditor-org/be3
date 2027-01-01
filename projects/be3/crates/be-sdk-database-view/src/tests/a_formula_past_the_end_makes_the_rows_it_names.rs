use super::*;

#[test]
fn a_formula_past_the_end_makes_the_rows_it_names() {
    let rows = |harness: &BeuiTest<TableRoot>| {
        let content = harness.content::<DatabaseContent>(None);
        content.root().rows.len()
    };
    let (mut harness, fields) = table(&[("A", DatabaseFieldType::Number)]);
    enter(&mut harness, 0, fields[0], "=SUM(A3:A5)");
    assert_eq!(rows(&harness), 5);
    enter(&mut harness, 3, fields[0], "8");
    assert_eq!(shown(&mut harness, &fields, 5), "8\n\n\n8\n");

    harness.click(cell(4, fields[0]));
    harness.key(Key::Delete, Modifiers::NONE);
    harness.run();
    assert_eq!(rows(&harness), 5, "its last one is named");
    undo(&mut harness);
    undo(&mut harness);
    assert_eq!(rows(&harness), 0, "in one step");
}
