use super::*;

#[test]
fn a_press_on_a_head_selects_its_column_and_its_menu_sorts() {
    let (mut harness, fields) = words(&[&["b", "1"], &["a", "2"]]);
    harness.click(format!("database-view.column.{}", fields[0]));
    harness.run();
    assert_eq!(copied_text(&mut harness), ["b\na"]);
    harness.click(format!("database-view.column-menu.{}", fields[0]));
    harness.run();
    harness.snapshot("the_menu_of_a_column");
    harness.click("database-view.column.sort-ascending");
    harness.run();
    harness.click(format!("database-view.column.{}", fields[1]));
    harness.run();
    assert_eq!(copied_text(&mut harness), ["2\n1"]);
}
