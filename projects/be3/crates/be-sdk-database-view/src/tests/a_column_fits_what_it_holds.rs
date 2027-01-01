use super::*;

#[test]
fn a_column_fits_what_it_holds() {
    let long = "what this cell says is longer than its column is wide";
    let (mut harness, fields) = words(&[&["a", "b"], &[long, "c"]]);
    let usual = harness.rect_of(&cell(0, fields[0])).width();
    harness.double_click(format!("database-view.column-edge.{}", fields[0]));
    harness.run();
    let wide = harness.rect_of(&cell(0, fields[0])).width();
    assert!(wide > usual, "{wide} over {usual}");
    harness.snapshot("a_column_as_wide_as_what_it_holds");

    harness.click(format!("database-view.column-menu.{}", fields[1]));
    harness.run();
    harness.click("database-view.column.fit");
    harness.run();
    let narrow = harness.rect_of(&cell(0, fields[1])).width();
    assert!(narrow < usual, "{narrow} under {usual}");
    undo(&mut harness);
    assert_eq!(harness.rect_of(&cell(0, fields[1])).width(), usual);
}
