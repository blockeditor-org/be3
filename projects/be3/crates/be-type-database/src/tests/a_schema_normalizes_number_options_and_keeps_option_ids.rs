use super::*;

#[test]
fn a_schema_normalizes_number_options_and_keeps_option_ids() {
    let (count, add_count) = Database::add_field("Count", DatabaseFieldType::Number);
    let (status, add_status) = Database::add_field("Status", DatabaseFieldType::Enum);
    let (open, add_open) = SchemaField::add_option(status, "Open");
    let schema = edited(
        &DatabaseContent::default(),
        [
            add_count,
            add_status,
            add_open,
            SchemaField::set_minimum(count, Some(20.0)),
            SchemaField::set_maximum(count, Some(10.0)),
            SchemaField::set_step(count, Some(-1.0)),
            EnumOption::rename(open, "Opened"),
            SchemaField::rename(status, "State"),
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
    let set = |schema, scale| edited(schema, [SchemaField::set_scale(count, scale)]);
    let minimum = |schema: &DatabaseContent| schema.root().fields()[0].number_options.minimum;
    let schema = edited(&schema, [SchemaField::set_minimum(count, Some(0.0))]);
    let logarithmic = set(&schema, DatabaseNumberScale::Logarithmic);
    assert_eq!(minimum(&logarithmic), None);
    let linear = set(&logarithmic, DatabaseNumberScale::Linear);
    assert_eq!(minimum(&linear), Some(0.0));

    let schema = edited(&schema, [EnumOption::remove(open)]);
    assert!(schema.root().fields()[1].enum_options.is_empty());
}
