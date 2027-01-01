use super::*;

fn numbers() -> (BeuiTest<TableRoot>, Vec<Uuid>) {
    let kinds = ["Each", "Seats", "Cost"].map(|name| (name, DatabaseFieldType::Number));
    let (mut harness, fields) = table(&kinds);
    fill(&mut harness, &fields, &[&["2", "3"], &["5", "7"]]);
    (harness, fields)
}

#[test]
fn a_formula_follows_the_cells_it_reads() {
    let (mut harness, fields) = numbers();
    enter(&mut harness, 0, fields[2], "=Each * Seats");
    enter(&mut harness, 1, fields[2], "=sum(C1, A2");
    assert_eq!(shown(&mut harness, &fields, 2), "2|3|6\n5|7|11");
    enter(&mut harness, 0, fields[0], "4");
    assert_eq!(shown(&mut harness, &fields, 2), "4|3|12\n5|7|17");

    enter(&mut harness, 0, fields[2], "=C2");
    let wrong = harness.accessible_description(&cell(1, fields[2]));
    assert_eq!(wrong.as_deref(), Some("It depends on itself."));
    harness.snapshot("a_formula_that_comes_to_nothing");
    undo(&mut harness);
    assert_eq!(shown(&mut harness, &fields, 2), "4|3|12\n5|7|17");

    enter(&mut harness, 1, fields[2], "9");
    assert_eq!(shown(&mut harness, &fields, 2), "4|3|12\n5|7|9");
}
