use super::*;

#[test]
fn the_schema_fills_its_pane() {
    let (harness, _) = editor();
    let schema = harness.rect_of("database.schema");
    assert!(
        schema.height() > harness.rect().height() / 2.0,
        "the editor of the schema has the pane's height: {schema:?}"
    );
}
