use super::*;

/// A field moved before the title, or made a text field there, takes nothing from it. What titles a
/// row once the title is gone is the first text field left.
#[test]
fn a_row_goes_on_being_named_by_its_title_as_fields_change_places() {
    let (count, add_count) = Database::add_field("Count", DatabaseFieldType::Number);
    let (name, add_name) = Database::add_field("Name", DatabaseFieldType::String);
    let (note, add_note) = Database::add_field("Note", DatabaseFieldType::String);
    let schema = edited(&DatabaseContent::default(), [add_count, add_name, add_note]);
    let title = |schema: &DatabaseContent| schema.root().title_field();
    assert_eq!(title(&schema), Some(name));

    let moved = edited(&schema, [Database::move_field(&schema, note, None)]);
    assert_eq!(moved.root().fields()[0].id, note);
    assert_eq!(title(&moved), Some(name));

    let text = DatabaseFieldType::String;
    let retyped = edited(&schema, [Database::set_field_type(&schema, count, text)]);
    assert_eq!(title(&retyped), Some(name));

    let removed = edited(&moved, [SchemaField::remove(name)]);
    assert_eq!(title(&removed), Some(note));
    let moved = edited(&removed, [Database::set_field_type(&removed, count, text)]);
    let moved = edited(&moved, [Database::move_field(&moved, count, None)]);
    assert_eq!(title(&moved), Some(note));
}
