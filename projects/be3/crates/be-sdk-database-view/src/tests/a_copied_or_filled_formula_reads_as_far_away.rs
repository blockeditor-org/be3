use super::*;
use crate::clip::CopiedCells;
use be_sdk_beui::beui::Input;
use beui::clipboard::ClipFormat as _;

fn copy(harness: &mut BeuiTest<TableRoot>, from: (usize, Uuid), to: (usize, Uuid)) {
    pick(harness, from.0, from.1);
    harness.key(Key::C, Modifiers::CTRL);
    pick(harness, to.0, to.1);
    let cells = harness.take_copied(CopiedCells::FORMAT).remove(0);
    harness.step(vec![Input::Paste(cells)]);
    harness.run();
}

#[test]
fn a_copied_or_filled_formula_reads_as_far_away() {
    let kinds = ["A", "B", "C"].map(|name| (name, DatabaseFieldType::Number));
    let (mut harness, fields) = table(&kinds);
    fill(&mut harness, &fields, &[&["1"], &["2"], &["3"]]);
    enter(&mut harness, 0, fields[1], "=A1 * 10");
    pick(&mut harness, 0, fields[1]);
    harness.drag("database-view.fill", cell(2, fields[1]));
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 3), "1|10|\n2|20|\n3|30|");

    copy(&mut harness, (1, fields[1]), (2, fields[2]));
    assert_eq!(shown(&mut harness, &fields, 3), "1|10|\n2|20|\n3|30|300");

    copy(&mut harness, (2, fields[1]), (3, fields[1]));
    enter(&mut harness, 3, fields[0], "4");
    assert_eq!(
        shown(&mut harness, &fields, 4),
        "1|10|\n2|20|\n3|30|300\n4|40|",
        "in a row it makes"
    );
}
