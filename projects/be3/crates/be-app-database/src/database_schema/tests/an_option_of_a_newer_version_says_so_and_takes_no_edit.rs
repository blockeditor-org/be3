use be_block_model::{Document, List, Model, ObjectId};
use be_type_database::database::DatabaseValue;
use be_type_database::database_schema::DatabaseFieldType;
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PaintedSchema {
    fields: List<PaintedField>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PaintedField {
    name: String,
    field_type: DatabaseFieldType,
    enum_options: List<PaintedOption>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PaintedOption {
    name: String,
    color: NewerColor,
}

/// As `ChoiceColor`, with one more.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerColor {
    #[default]
    #[schema(default)]
    Gray,
    Blue,
    Teal,
    Green,
    Yellow,
    Orange,
    Red,
    Pink,
    Purple,
    Gold,
}

/// A choice whose color only a newer version knows says so beside its name, takes no change of
/// what it is, and is moved, made the default and deleted as any.
#[test]
fn an_option_of_a_newer_version_says_so_and_takes_no_edit() {
    let [status, won, lost] = [1, 2, 3].map(Uuid::from_u128);
    let option = |id, name: &str, color| {
        let name = name.to_owned();
        (ObjectId::from_uuid(id), PaintedOption { name, color })
    };
    let field = PaintedField {
        name: "Status".to_owned(),
        field_type: DatabaseFieldType::Enum,
        enum_options: List::with_ids([
            option(won, "Won", NewerColor::Gold),
            option(lost, "Lost", NewerColor::Red),
        ]),
    };
    let newer = Document::new(&PaintedSchema {
        fields: List::with_ids([(ObjectId::from_uuid(status), field)]),
    });
    let mut harness = editor();
    harness.hold(
        None,
        DatabaseSchemaContent::from_bytes(&newer.to_bytes()).expect("the schema reads"),
    );
    harness.run();
    harness.snapshot("an_option_of_a_newer_version_says_so");

    let before = schema(&harness);
    for control in ["icon", "color", "closed"] {
        harness.click(format!("database-schema.enum.{status}.{won}.{control}"));
        harness.run();
        assert_eq!(schema(&harness), before, "{control} takes no change");
    }
    harness.click(format!("database-schema.enum.{status}.{won}.default"));
    harness.click(format!("database-schema.enum.{status}.{won}.down"));
    harness.run();
    let field = schema(&harness).fields().remove(0);
    assert_eq!(field.default_value(), Some(&DatabaseValue::Enum(won)));
    let order: Vec<Uuid> = field.enum_options.iter().map(|option| option.id).collect();
    assert_eq!(order, [lost, won]);
    harness.click(format!("database-schema.enum.{status}.{won}.delete"));
    harness.run();
    assert_eq!(schema(&harness).fields()[0].enum_options.len(), 1);
}
