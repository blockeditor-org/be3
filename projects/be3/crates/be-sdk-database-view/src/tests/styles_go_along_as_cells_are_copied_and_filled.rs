use super::*;
use crate::clip::CopiedCells;
use be_sdk_beui::beui::Input;
use be_type_database::database_schema::ChoiceColor;
use beui::clipboard::ClipFormat as _;

#[test]
fn styles_go_along_as_cells_are_copied_and_filled() {
    let kinds = ["A", "B"].map(|name| (name, DatabaseFieldType::Number));
    let (mut harness, fields) = table(&kinds);
    fill(
        &mut harness,
        &fields,
        &[&["1", "10"], &["2", "20"], &["3", "30"]],
    );
    let parts = [
        StylePart::Bold(true),
        StylePart::Highlight(Some(ChoiceColor::Yellow)),
        StylePart::Number(currency("EUR")),
    ];
    restyle(&mut harness, 0, fields[0], &parts);
    let styled = style(&harness, 0, fields[0]);

    harness.click(cell(0, fields[0]));
    harness.key(Key::C, Modifiers::CTRL);
    harness.click(cell(1, fields[1]));
    let cells = harness.take_copied(CopiedCells::FORMAT).remove(0);
    harness.step(vec![Input::Paste(cells)]);
    harness.run();
    assert_eq!(said(&harness), "€1.00|10\n2|€1.00\n3|30");
    assert_eq!(style(&harness, 1, fields[1]), styled);
    undo(&mut harness);
    assert_eq!(said(&harness), "€1.00|10\n2|20\n3|30");
    assert_eq!(style(&harness, 1, fields[1]), CellStyle::default());

    // Clearing a cell leaves how it looks.
    harness.click(cell(0, fields[0]));
    harness.key(Key::Delete, Modifiers::NONE);
    harness.run();
    assert_eq!(style(&harness, 0, fields[0]), styled);
    undo(&mut harness);

    harness.key(Key::ArrowDown, Modifiers::SHIFT);
    harness.key(Key::ArrowDown, Modifiers::SHIFT);
    harness.key(Key::D, Modifiers::CTRL);
    harness.run();
    assert_eq!(style(&harness, 2, fields[0]), styled);
}
