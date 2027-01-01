use super::*;

#[test]
fn a_number_typed_with_its_sign_sets_how_its_cell_writes_it() {
    let (mut harness, fields) = table(&[("A", DatabaseFieldType::Number)]);
    let field = fields[0];
    harness.click(cell(0, field));
    for text in ["5%", "€1,234.5", "1,000"] {
        harness.type_text(text);
        harness.key(Key::Enter, Modifiers::NONE);
        harness.run();
    }
    assert_eq!(said(&harness), "5%\n€1,234.50\n1000");

    // A cell is typed in as it is held, and a percent takes a plain number as one.
    harness.click(cell(0, field));
    harness.type_text("7.25");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(said(&harness), "7.25%\n€1,234.50\n1000");
    assert_eq!(copied_text(&mut harness), ["1234.5"]);

    undo(&mut harness);
    assert_eq!(said(&harness), "5%\n€1,234.50\n1000");
}
