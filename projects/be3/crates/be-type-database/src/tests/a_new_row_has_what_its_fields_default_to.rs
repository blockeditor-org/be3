use super::*;

/// A default is a value of its field's type; one left from before the field changed its type, or of
/// an option removed since, goes into no row.
#[test]
fn a_new_row_has_what_its_fields_default_to() {
    let (hours, add_hours) = DatabaseSchema::add_field("Hours", DatabaseFieldType::Number);
    let (status, add_status) = DatabaseSchema::add_field("Status", DatabaseFieldType::Enum);
    let (open, add_open) = DatabaseSchema::add_enum_option(status, "Open");
    let (number, choice) = (DatabaseValue::Number(8.0), DatabaseValue::Enum(open));
    let schema = edited(
        &DatabaseSchemaContent::default(),
        [
            add_hours,
            add_status,
            add_open,
            DatabaseSchema::set_default(hours, Some(number.clone())),
            DatabaseSchema::set_default(status, Some(choice.clone())),
        ],
    );
    let defaults = |schema: &DatabaseSchemaContent| schema.root().defaults();
    assert_eq!(
        defaults(&schema),
        [(hours, number.clone()), (status, choice)]
    );

    let text = DatabaseFieldType::String;
    let retyped = edited(
        &schema,
        [
            DatabaseSchema::set_field_type(&schema, hours, text),
            DatabaseSchema::remove_enum_option(open),
        ],
    );
    assert_eq!(defaults(&retyped), []);
}
