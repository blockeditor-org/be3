use super::*;

#[test]
fn a_schema_normalizes_number_options_and_keeps_option_ids() {
    let (count, add_count) = DatabaseSchema::add_field("Count", DatabaseFieldType::Number);
    let (status, add_status) = DatabaseSchema::add_field("Status", DatabaseFieldType::Enum);
    let (open, add_open) = DatabaseSchema::add_enum_option(status, "Open");
    let schema = edited(
        &DatabaseSchemaContent::default(),
        [
            add_count,
            add_status,
            add_open,
            DatabaseSchema::set_minimum(count, Some(20.0)),
            DatabaseSchema::set_maximum(count, Some(10.0)),
            DatabaseSchema::set_step(count, Some(-1.0)),
            DatabaseSchema::rename_enum_option(open, "Opened"),
            DatabaseSchema::rename_field(status, "State"),
        ],
    );

    let fields = schema.root().fields();
    assert_eq!(fields[0].id, count);
    assert_eq!(
        fields[0].number_options,
        DatabaseNumberOptions {
            minimum: Some(10.0),
            maximum: Some(20.0),
            step: None,
            scale: DatabaseNumberScale::Linear,
        }
    );
    assert_eq!(fields[1].id, status);
    assert_eq!(fields[1].name, "State");
    assert_eq!(fields[1].enum_options[0].id, open);
    assert_eq!(fields[1].enum_options[0].name, "Opened");

    // A bound that another scale has no use for is there again with the scale that has.
    let set = |schema, scale| edited(schema, [DatabaseSchema::set_scale(count, scale)]);
    let minimum = |schema: &DatabaseSchemaContent| schema.root().fields()[0].number_options.minimum;
    let schema = edited(&schema, [DatabaseSchema::set_minimum(count, Some(0.0))]);
    let logarithmic = set(&schema, DatabaseNumberScale::Logarithmic);
    assert_eq!(minimum(&logarithmic), None);
    let linear = set(&logarithmic, DatabaseNumberScale::Linear);
    assert_eq!(minimum(&linear), Some(0.0));

    let schema = edited(&schema, [DatabaseSchema::remove_enum_option(open)]);
    assert!(schema.root().fields()[1].enum_options.is_empty());
}
