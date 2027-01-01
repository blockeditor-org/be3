use super::*;

#[test]
fn a_schema_field_removed_on_one_side_and_renamed_on_the_other_stays_removed() {
    let (field, add) = Database::add_field("Name", DatabaseFieldType::String);
    let base = edited(&DatabaseContent::default(), [add]);
    let ours = edited(&base, [SchemaField::remove(field)]);
    let theirs = edited(&base, [SchemaField::rename(field, "Full name")]);

    let (merged, conflicts) = merged(&base, &ours, &theirs);

    assert_eq!(conflicts, 1);

    assert!(merged.root().fields().is_empty());
}
