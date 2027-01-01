use super::*;
use be_sdk_beui::beui::Input;
use beui::clipboard::ClipItem;

#[test]
fn one_cell_pasted_over_a_range_fills_it() {
    let (mut harness, fields) = words(&[&["a", "b"], &["c", "d"]]);
    harness.drag(cell(0, fields[0]), cell(1, fields[1]));
    harness.step(vec![Input::Paste(ClipItem::text("x"))]);
    harness.run();
    assert_eq!(said(&harness), "x|x\nx|x");
}
