use super::*;
use crate::clip::CopiedCells;
use be_sdk_beui::beui::Input;
use beui::clipboard::ClipFormat as _;

#[test]
fn cells_are_cut_and_pasted_and_one_undo_takes_it_back() {
    let kinds = [
        ("A", DatabaseFieldType::String),
        ("B", DatabaseFieldType::Number),
    ];
    let (mut harness, fields) = table(&kinds);
    fill(&mut harness, &fields, &[&["a", "1"], &["b", "2"]]);
    harness.drag(cell(0, fields[0]), cell(1, fields[1]));
    harness.key(Key::X, Modifiers::CTRL);
    harness.run();
    assert_eq!(said(&harness), "");
    let cells = harness.take_copied(CopiedCells::FORMAT).remove(0);
    undo(&mut harness);
    assert_eq!(said(&harness), "a|1\nb|2");

    harness.click(cell(2, fields[0]));
    harness.step(vec![Input::Paste(cells)]);
    harness.run();
    assert_eq!(said(&harness), "a|1\nb|2\na|1\nb|2");
    undo(&mut harness);
    assert_eq!(said(&harness), "a|1\nb|2");
}
