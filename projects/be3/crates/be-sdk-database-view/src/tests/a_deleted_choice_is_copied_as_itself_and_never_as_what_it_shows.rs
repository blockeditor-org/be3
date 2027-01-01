use super::*;
use crate::clip::CopiedCells;
use be_sdk_beui::beui::Input;
use beui::clipboard::ClipFormat as _;

#[test]
fn a_deleted_choice_is_copied_as_itself_and_never_as_what_it_shows() {
    let (mut harness, fields) = table(&[
        ("Status", DatabaseFieldType::Enum),
        ("Note", DatabaseFieldType::String),
    ]);
    let [status, note] = fields[..] else {
        unreachable!("two fields were made")
    };
    let gone = DatabaseValue::Enum(Uuid::from_u128(7));
    let noted = DatabaseValue::String("kept".into());
    for values in [vec![(status, gone.clone())], vec![(note, noted.clone())]] {
        let (_, edit) = Database::add_row(Made::default(), values);
        harness.edit::<DatabaseContent>(None, &edit);
    }
    harness.run();
    let held = |harness: &BeuiTest<TableRoot>| {
        let held = harness.content::<DatabaseContent>(None).root();
        let cells = held.rows.iter().map(|row| {
            let value = |field| row.value(field).cloned();
            [value(status), value(note)]
        });
        cells.collect::<Vec<[Option<DatabaseValue>; 2]>>()
    };
    harness.click(cell(0, status));
    harness.key(Key::C, Modifiers::CTRL);
    let copied = harness.take_copied(CopiedCells::FORMAT).remove(0);
    harness.click(cell(1, status));
    harness.step(vec![Input::Paste(copied.clone())]);
    harness.run();
    let both = [
        [Some(gone.clone()), None],
        [Some(gone.clone()), Some(noted.clone())],
    ];
    assert_eq!(held(&harness), both, "in its own column");

    harness.click(cell(1, note));
    harness.step(vec![Input::Paste(copied)]);
    harness.run();
    assert_eq!(held(&harness), both, "another column has no such thing");

    harness.click(cell(1, status));
    harness.key(Key::Delete, Modifiers::NONE);
    harness.key(Key::ArrowUp, Modifiers::NONE);
    harness.key(Key::ArrowDown, Modifiers::SHIFT);
    harness.key(Key::D, Modifiers::CTRL);
    harness.run();
    assert_eq!(held(&harness), both, "filled down");
    harness.drag(cell(0, status), cell(0, note));
    harness.key(Key::R, Modifiers::CTRL);
    harness.run();
    assert_eq!(held(&harness), both, "filled across");
}
