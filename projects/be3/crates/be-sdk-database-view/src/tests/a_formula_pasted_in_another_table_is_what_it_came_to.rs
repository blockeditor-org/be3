use super::*;
use crate::clip::CopiedCells;
use be_sdk_beui::beui::Input;
use beui::clipboard::ClipFormat as _;

#[test]
fn a_formula_pasted_in_another_table_is_what_it_came_to() {
    let (mut harness, fields) = numbers();
    enter(&mut harness, 0, fields[2], "=Each*Seats");
    enter(&mut harness, 1, fields[2], "=Each/0");
    let copied = [0, 1].map(|line| {
        pick(&mut harness, line, fields[2]);
        harness.key(Key::C, Modifiers::CTRL);
        let item = harness.take_copied(CopiedCells::FORMAT).remove(0);
        CopiedCells {
            table: Some(Uuid::from_u128(0xdb_1009)),
            ..CopiedCells::of(&item).unwrap()
        }
    });
    for (line, cells) in copied.iter().enumerate() {
        pick(&mut harness, line, fields[1]);
        harness.step(vec![Input::Paste(cells.to_item())]);
        harness.run();
    }
    assert_eq!(said(&harness).split('|').nth(1), Some("6"));
    assert_eq!(shown(&mut harness, &fields, 2), "2|6|12\n5|7|#DIV/0");
}
