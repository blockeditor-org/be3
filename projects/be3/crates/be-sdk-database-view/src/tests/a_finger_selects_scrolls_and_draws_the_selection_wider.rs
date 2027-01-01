use super::*;

#[test]
fn a_finger_selects_scrolls_and_draws_the_selection_wider() {
    let rows: Vec<[String; 2]> = (0..60)
        .map(|row| [format!("a{row}"), format!("b{row}")])
        .collect();
    let rows: Vec<[&str; 2]> = rows
        .iter()
        .map(|row| [row[0].as_str(), row[1].as_str()])
        .collect();
    let rows: Vec<&[&str]> = rows.iter().map(|row| row.as_slice()).collect();
    let (mut harness, fields) = words(&rows);
    harness.tap(cell(1, fields[0]));
    harness.run();
    assert_eq!(copied_text(&mut harness), ["a1"]);
    harness.snapshot("a_cell_tapped");

    harness.swipe("database-view.selection.end", cell(3, fields[1]));
    harness.run();
    let held = "a1\tb1\na2\tb2\na3\tb3";
    assert_eq!(copied_text(&mut harness), [held]);
    harness.snapshot("cells_selected_by_a_finger");

    harness.swipe(cell(10, fields[0]), cell(3, fields[0]));
    harness.run();
    assert_eq!(copied_text(&mut harness), [held], "a drag scrolls");

    harness.tap(cell(12, fields[1]));
    harness.tap(cell(12, fields[1]));
    harness.run();
    assert!(
        harness.shown("database-view.typing"),
        "a second tap types in it"
    );
}
