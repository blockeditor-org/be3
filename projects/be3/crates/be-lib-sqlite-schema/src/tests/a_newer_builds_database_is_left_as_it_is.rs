use super::*;

#[test]
fn a_newer_builds_database_is_left_as_it_is() {
    let connection = noted();
    PAGES.prepare(&connection).unwrap();
    let left = dump(&connection);
    let refused = |build: &Database| {
        let error = build.prepare(&connection).unwrap_err();
        assert!(matches!(error, SchemaError::Newer(_)), "{error}");
        assert_eq!(dump(&connection), left);
    };
    refused(&NOTES);
    refused(&Database {
        schema: NOTES.schema,
        steps: &PAGES.steps[..1],
    });
}
