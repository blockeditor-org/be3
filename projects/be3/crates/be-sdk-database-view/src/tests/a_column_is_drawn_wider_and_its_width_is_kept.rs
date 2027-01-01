use super::*;

#[test]
fn a_column_is_drawn_wider_and_its_width_is_kept() {
    let (mut harness, fields) = words(&[&["a", "b"]]);
    let usual = harness.rect_of(&cell(0, fields[0])).width();
    let edge = format!("database-view.column-edge.{}", fields[0]);
    let from = harness.rect_of(&edge).center();
    harness.drag_along(&[
        from,
        from + Vec2::new(30.0, 0.0),
        from + Vec2::new(60.0, 0.0),
    ]);
    harness.run();
    assert_eq!(harness.rect_of(&cell(0, fields[0])).width(), usual + 60.0);
    let widths = |harness: &BeuiTest<TableRoot>| {
        let content = harness.content::<DatabaseContent>(None);
        let view = content.read::<DatabaseView>(Database::VIEW_ID).unwrap();
        view.widths.iter().count()
    };
    assert_eq!(widths(&harness), 1);
    undo(&mut harness);
    assert_eq!(widths(&harness), 0, "in one step");

    harness.click(format!("database-view.column-menu.{}", fields[0]));
    harness.run();
    harness.click("database-view.column.wider");
    harness.run();
    assert_eq!(harness.rect_of(&cell(0, fields[0])).width(), usual + 20.0);
    harness.click("database-view.column.usual-width");
    harness.run();
    assert_eq!(widths(&harness), 0);
}
