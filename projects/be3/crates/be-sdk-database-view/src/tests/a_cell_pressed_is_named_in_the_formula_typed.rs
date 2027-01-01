use super::*;

#[test]
fn a_cell_pressed_is_named_in_the_formula_typed() {
    let (mut harness, fields) = numbers();
    let [each, seats, cost] = fields[..] else {
        unreachable!("there are three");
    };
    let typed = |harness: &BeuiTest<TableRoot>| harness.label("database-view.typing");
    pick(&mut harness, 0, cost);
    harness.type_text("=");
    harness.run();
    harness.click(cell(0, each));
    harness.run();
    assert_eq!(typed(&harness), "=Each", "the cell of its own row");
    harness.click(cell(1, seats));
    harness.run();
    assert_eq!(typed(&harness), "=B2", "in the place of the last");

    harness.type_text("*SUM(");
    harness.run();
    harness.drag(cell(1, seats), cell(0, each));
    harness.run();
    assert_eq!(typed(&harness), "=B2*SUM(A1:B2");
    harness.snapshot_looks("the_cells_a_formula_names");
    harness.click(format!("database-view.column.{seats}"));
    harness.run();
    assert_eq!(typed(&harness), "=B2*SUM(Seats");
    harness.type_text(")-");
    harness.run();
    harness.tap(cell(0, seats));
    harness.run();
    assert_eq!(typed(&harness), "=B2*SUM(Seats)-Seats");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 2), "2|3|67\n5|7|");

    // After a whole name there is nothing to name a cell in.
    pick(&mut harness, 1, cost);
    harness.type_text("=Each");
    harness.run();
    harness.click(cell(0, each));
    harness.run();
    assert!(!harness.shown("database-view.typing"));
    assert_eq!(shown(&mut harness, &fields, 2), "2|3|67\n5|7|5");
}
