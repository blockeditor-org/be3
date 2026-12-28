use be_block_model::{Document, List, Misread, Model, ObjectId};
use be_type_database::database_schema::DatabaseFieldType;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RuinedSchema {
    fields: List<RuinedField>,
}

/// A field whose type is a word.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RuinedField {
    name: String,
    field_type: String,
}

/// What was the field's type is lost, so it stands as a text and is chosen again, that same type
/// too.
#[test]
fn a_damaged_field_says_so_until_its_type_is_chosen_again() {
    let spent = Uuid::from_u128(1);
    let field = RuinedField {
        name: "Spent".to_owned(),
        field_type: "money".to_owned(),
    };
    let ruined = Document::new(&RuinedSchema {
        fields: List::with_ids([(ObjectId::from_uuid(spent), field)]),
    });
    let mut harness = editor();
    harness.hold(
        None,
        DatabaseSchemaContent::from_bytes(&ruined.to_bytes()).expect("the schema reads"),
    );
    harness.run();
    assert_eq!(schema(&harness).fields()[0].misread, Some(Misread::Damaged));
    harness.snapshot("a_damaged_field_says_so_until_its_type_is_chosen_again");

    harness.click(format!("database-schema.type.{spent}"));
    harness.run();
    harness.key(beui::Key::Enter, beui::Modifiers::NONE);
    harness.run();
    let field = schema(&harness).fields().remove(0);
    assert_eq!(field.field_type, DatabaseFieldType::String);
    assert_eq!(field.misread, None);
}
