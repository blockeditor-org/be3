use super::*;
use be_type_database::database_schema::{DatabaseFieldType, DatabaseNumberScale};

#[test]
fn configured_fields_paint_on_separate_lines() {
    let mut harness = editor();
    let (status, add_status) = DatabaseSchema::add_field("Status", DatabaseFieldType::Enum);
    let (_, add_ready) = SchemaField::add_option(status, "Ready");
    let (_, add_blocked) = SchemaField::add_option(status, "Blocked");
    let (estimate, add_estimate) = DatabaseSchema::add_field("Estimate", DatabaseFieldType::Number);
    let (attachment, add_attachment) =
        DatabaseSchema::add_field("Attachment", DatabaseFieldType::Block);
    for edit in [
        add_status,
        add_ready,
        add_blocked,
        add_estimate,
        SchemaField::set_minimum(estimate, Some(1.0)),
        SchemaField::set_maximum(estimate, Some(100.0)),
        SchemaField::set_step(estimate, Some(1.1)),
        SchemaField::set_scale(estimate, DatabaseNumberScale::Logarithmic),
        add_attachment,
        SchemaField::set_block_type(attachment, Some(Uuid::from_u128(7))),
    ] {
        harness.edit::<DatabaseSchemaContent>(None, &edit);
    }
    harness.run();
    harness.snapshot("configured_fields_paint_on_separate_lines");
    harness.snapshot_looks("the_fields_of_a_database");
}
