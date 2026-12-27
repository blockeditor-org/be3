use super::*;

#[test]
fn cells_set_in_a_new_row_by_two_peers_at_once_share_the_row() {
    let (name, age) = (Uuid::new_v4(), Uuid::new_v4());
    let base = DatabaseContent::default();
    let ours = Database::set_cell(
        &base,
        0,
        name,
        Some(DatabaseValue::String("Ada".to_owned())),
    );
    let theirs = Database::set_cell(&base, 0, age, Some(DatabaseValue::Number(36.0)));

    let sequenced = edited(&base, [ours, theirs]);

    let rows = sequenced.root().rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].value(name),
        Some(&DatabaseValue::String("Ada".to_owned()))
    );
    assert_eq!(rows[0].value(age), Some(&DatabaseValue::Number(36.0)));
}
