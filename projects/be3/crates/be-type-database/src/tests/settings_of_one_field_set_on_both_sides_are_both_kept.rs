use super::*;

/// Bounds that cross once both are there are read the right way round.
#[test]
fn settings_of_one_field_set_on_both_sides_are_both_kept() {
    let (count, add_count) = Database::add_field("Count", DatabaseFieldType::Number);
    let (parent, add_parent) = Database::add_field("Parent", DatabaseFieldType::Relation);
    let base = edited(&DatabaseContent::default(), [add_count, add_parent]);
    let ours = [
        SchemaField::set_minimum(count, Some(20.0)),
        SchemaField::set_multiple(parent, true),
    ];
    let theirs = [
        SchemaField::set_maximum(count, Some(10.0)),
        SchemaField::set_inverse(parent, "Children"),
    ];

    let (merged, conflicts) = merged(&base, &edited(&base, ours), &edited(&base, theirs));
    assert_eq!(conflicts, 0);
    let fields = merged.root().fields();
    let number = fields[0].number_options;
    assert_eq!((number.minimum, number.maximum), (Some(10.0), Some(20.0)));
    let relation = &fields[1].relation_options;
    assert!(relation.multiple);
    assert_eq!(relation.inverse, "Children");
}
