use super::*;

/// A field moved before the title, or made a text field there, takes nothing from it. What titles a
/// row once the title is gone is the first text field left.
#[test]
fn a_row_goes_on_being_named_by_its_title_as_fields_change_places() {
    let (count, add_count) = DatabaseSchema::add_field("Count", DatabaseFieldType::Number);
    let (name, add_name) = DatabaseSchema::add_field("Name", DatabaseFieldType::String);
    let (note, add_note) = DatabaseSchema::add_field("Note", DatabaseFieldType::String);
    let schema = edited(
        &DatabaseSchemaContent::default(),
        [add_count, add_name, add_note],
    );
    let title = |schema: &DatabaseSchemaContent| schema.root().title_field();
    assert_eq!(title(&schema), Some(name));

    let moved = edited(&schema, [DatabaseSchema::move_field(&schema, note, None)]);
    assert_eq!(moved.root().fields()[0].id, note);
    assert_eq!(title(&moved), Some(name));

    let text = DatabaseFieldType::String;
    let retyped = edited(
        &schema,
        [DatabaseSchema::set_field_type(&schema, count, text)],
    );
    assert_eq!(title(&retyped), Some(name));

    let removed = edited(&moved, [DatabaseSchema::remove_field(name)]);
    assert_eq!(title(&removed), Some(note));
    let moved = edited(
        &removed,
        [DatabaseSchema::set_field_type(&removed, count, text)],
    );
    let moved = edited(&moved, [DatabaseSchema::move_field(&moved, count, None)]);
    assert_eq!(title(&moved), Some(note));
}
