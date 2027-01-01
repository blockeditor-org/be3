use super::*;

#[test]
fn the_corner_of_the_selection_fills_on() {
    let kinds = [
        ("A", DatabaseFieldType::String),
        ("B", DatabaseFieldType::Number),
    ];
    let (mut harness, fields) = table(&kinds);
    fill(
        &mut harness,
        &fields,
        &[&["x", "1"], &["y", "3"], &["", ""], &["", ""], &["z", ""]],
    );
    harness.drag(cell(0, fields[0]), cell(1, fields[1]));
    harness.run();
    harness.drag("database-view.fill", cell(3, fields[1]));
    harness.run();
    assert_eq!(said(&harness), "x|1\ny|3\nx|5\ny|7\nz|");
    undo(&mut harness);
    assert_eq!(said(&harness), "x|1\ny|3\n|\n|\nz|", "in one step");

    harness.click(cell(1, fields[0]));
    harness.key(Key::ArrowDown, Modifiers::SHIFT);
    harness.key(Key::D, Modifiers::CTRL);
    harness.run();
    assert_eq!(said(&harness), "x|1\ny|3\ny|\n|\nz|");

    harness.click(cell(1, fields[1]));
    harness.double_click("database-view.fill");
    harness.run();
    assert_eq!(
        said(&harness),
        "x|1\ny|3\ny|3\n|3\nz|3",
        "as far as there are rows"
    );
}
