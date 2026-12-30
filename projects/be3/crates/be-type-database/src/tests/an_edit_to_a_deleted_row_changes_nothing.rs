use super::*;
use crate::database::RowRef;

#[test]
fn an_edit_to_a_deleted_row_changes_nothing() {
    let (title, blocks) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let text = |text: &str| DatabaseValue::String(text.into());
    let (kept, add_kept) = Database::add_row(Made::default(), [(title, text("Kept"))]);
    let (gone, add_gone) = Database::add_row(Made::default(), [(title, text("Gone"))]);
    let target = RowRef {
        database: Uuid::from_u128(3),
        row: kept.as_uuid(),
    };
    let database = edited(
        &DatabaseContent::default(),
        [
            add_kept,
            add_gone,
            Database::link(gone, blocks, target),
            Database::remove_row(gone),
        ],
    );
    for edit in [
        Database::set_value(gone, title, Some(&text("Back").into())),
        Database::set_value(gone, title, None),
        Database::link(gone, blocks, target),
        Database::unlink(gone, blocks, target),
        Database::set_page(gone, Some(Uuid::from_u128(4))),
        Database::move_row(gone, Some(kept)),
        Database::remove_row(gone),
    ] {
        assert!(database.step(&edit).is_none(), "{edit:?}");
        assert!(edited(&database, [edit.clone()]) == database, "{edit:?}");
    }
}
