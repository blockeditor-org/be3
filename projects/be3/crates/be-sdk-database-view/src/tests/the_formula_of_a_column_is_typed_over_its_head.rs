use super::*;

#[test]
fn the_formula_of_a_column_is_typed_over_its_head() {
    let (mut harness, fields) = numbers();
    let open = |harness: &mut BeuiTest<TableRoot>| {
        harness.click(format!("database-view.column-menu.{}", fields[2]));
        harness.run();
        harness.click("database-view.column.formula");
        harness.run();
    };
    open(&mut harness);
    harness.type_text("Each*");
    harness.run();
    harness.click(cell(1, fields[1]));
    harness.run();
    let typed = harness.label("database-view.typing");
    assert_eq!(typed, "=Each*Seats");
    harness.snapshot("the_formula_of_a_column");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 2), "2|3|6\n5|7|35");

    let column = harness.content::<DatabaseContent>(None).root().fields();
    assert!(column[2].formula.is_some());
    open(&mut harness);
    harness.key(Key::A, Modifiers::CTRL);
    harness.key(Key::Backspace, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 2), "2|3|\n5|7|");
    undo(&mut harness);
    assert_eq!(shown(&mut harness, &fields, 2), "2|3|6\n5|7|35");
}
