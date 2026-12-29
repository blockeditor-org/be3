use super::*;
use be_sdk_beui::beui::Vec2;
use be_type_database::database_schema::DatabaseFieldType;

#[test]
fn in_a_narrow_pane_a_fields_line_wraps() {
    let mut harness = editor();
    let mut controls = Vec::new();
    for (kind, own) in [
        (DatabaseFieldType::String, None),
        (DatabaseFieldType::Number, Some("number.{}.minimum")),
        (DatabaseFieldType::Relation, Some("relation.{}.multiple")),
    ] {
        let (id, add) = DatabaseSchema::add_field("Field", kind);
        harness.edit::<DatabaseSchemaContent>(None, &add);
        for control in ["name.{}", "type.{}", "delete.{}"].into_iter().chain(own) {
            let control = control.replace("{}", &id.to_string());
            controls.push(format!("database-schema.{control}"));
        }
    }

    harness.set_size(Vec2::new(260.0, 1600.0));
    harness.settle();

    let pane = harness.rect();
    for control in controls {
        let rect = harness.rect_of(&control);
        assert!(
            rect.left() >= pane.left() && rect.right() <= pane.right(),
            "{control} is within the pane: {rect:?} in {pane:?}"
        );
    }
}
