use super::*;

#[test]
fn a_cell_set_while_someone_clears_the_last_one_in_its_row_is_kept() {
    let (name, age) = (Uuid::new_v4(), Uuid::new_v4());
    let empty = DatabaseContent::default();
    let base = edited(
        &empty,
        [Database::set_cell(
            &empty,
            Made::default(),
            0,
            name,
            Some(DatabaseValue::String("Ada".to_owned()).into()),
        )],
    );
    let clear = Database::set_cell(&base, Made::default(), 0, name, None);
    let set = Database::set_cell(
        &base,
        Made::default(),
        0,
        age,
        Some(DatabaseValue::Number(36.0).into()),
    );

    let sequenced = edited(&base, [set, clear]);

    let rows = sequenced.root().rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].value(name), None);
    assert_eq!(rows[0].value(age), Some(&DatabaseValue::Number(36.0)));
}
