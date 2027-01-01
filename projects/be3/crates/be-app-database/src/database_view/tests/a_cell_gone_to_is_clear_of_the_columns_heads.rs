use be_sdk_beui::Modifiers;

use super::*;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

/// A cell gone to with the keyboard is brought clear of the heads that stay over the rows.
#[test]
fn a_cell_gone_to_is_clear_of_the_columns_heads() {
    let mut table = many(DatabaseViewKind::Spreadsheet);
    table.harness.set_size(PHONE);
    table.harness.settle();
    let name = table.fields[0];
    let cell = |row: usize| format!("database-view.cell.{row}.{name}");
    table
        .harness
        .scroll("database-view.spreadsheet", Vec2::new(0.0, 400.0));
    table.harness.settle();
    table.harness.click(cell(14));
    table.harness.settle();
    for _ in 0..9 {
        table.harness.key(Key::ArrowUp, Modifiers::NONE);
        table.harness.settle();
    }
    let column = format!("database-view.column.{name}");
    let (head, cell) = (
        table.harness.rect_of(&column),
        table.harness.rect_of(&cell(5)),
    );
    assert!(
        cell.top() >= head.bottom() - 0.5,
        "{cell:?} under the head at {head:?}"
    );
}
