use super::*;

#[test]
fn the_menu_of_the_cells_opens_by_a_secondary_press_or_a_key() {
    let (mut harness, fields) = words(&[&["a", "b"], &["c", "d"]]);
    harness.click_with(cell(1, fields[0]), PointerButton::Secondary);
    harness.run();
    harness.snapshot("the_menu_of_the_cells");
    harness.click("database-view.cells.clear");
    harness.run();
    assert_eq!(said(&harness), "a|b\n|d");

    harness.key(Key::F10, Modifiers::SHIFT);
    harness.run();
    assert!(harness.shown("database-view.cells.fill-down"));
    harness.key(Key::Escape, Modifiers::NONE);
    harness.run();
    assert!(!harness.shown("database-view.cells.fill-down"));
    harness.type_text("z");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(
        said(&harness),
        "a|b\nz|d",
        "the cells have the keyboard again"
    );
}
