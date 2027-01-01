use super::*;

#[test]
fn a_formula_is_typed_by_names_that_are_suggested() {
    let (mut harness, fields) = numbers();
    let typed = |harness: &BeuiTest<TableRoot>| harness.label("database-view.typing");
    pick(&mut harness, 0, fields[2]);
    harness.type_text("=Se");
    harness.run();
    harness.key(Key::Tab, Modifiers::NONE);
    harness.run();
    assert_eq!(typed(&harness), "=Seats");

    harness.type_text("*s");
    harness.run();
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::ArrowUp, Modifiers::NONE);
    harness.run();
    harness.snapshot_looks("names_are_suggested");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(typed(&harness), "=Seats*SUM(");

    harness.type_text("Ea");
    harness.run();
    harness.tap("database-view.suggestion.0");
    harness.run();
    assert_eq!(typed(&harness), "=Seats*SUM(Each");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 2), "2|3|21\n5|7|");

    // Without its `)` it is read as if it had it.
    enter(&mut harness, 1, fields[2], "=a1+B2");
    assert_eq!(shown(&mut harness, &fields, 2), "2|3|21\n5|7|9");
}
