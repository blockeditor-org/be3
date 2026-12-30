use super::*;

/// A default is a value of its field's type; one left from before the field changed its type, or of
/// an option removed since, goes into no row.
#[test]
fn a_new_row_has_what_its_fields_default_to() {
    let (hours, add_hours) = Database::add_field("Hours", DatabaseFieldType::Number);
    let (status, add_status) = Database::add_field("Status", DatabaseFieldType::Enum);
    let (open, add_open) = SchemaField::add_option(status, "Open");
    let (number, choice) = (DatabaseValue::Number(8.0), DatabaseValue::Enum(open));
    let schema = edited(
        &DatabaseContent::default(),
        [
            add_hours,
            add_status,
            add_open,
            SchemaField::set_default(hours, Some(number.clone())),
            SchemaField::set_default(status, Some(choice.clone())),
        ],
    );
    let defaults = |table: &DatabaseContent| defaults(&Database::fields_of(table));
    assert_eq!(
        defaults(&schema),
        [(hours, number.clone()), (status, choice)]
    );

    let text = DatabaseFieldType::String;
    let retyped = edited(
        &schema,
        [
            Database::set_field_type(&schema, hours, text),
            EnumOption::remove(open),
        ],
    );
    assert_eq!(defaults(&retyped), []);
}
