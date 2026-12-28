use super::*;

/// What is no sound database is told as SQLite tells it, which the person may start over from,
/// though it was a step that found it.
#[test]
fn a_corrupt_file_is_no_steps_fault() {
    fn corrupt(_: &Connection) -> Result<(), StepError> {
        let code = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT);
        Err(rusqlite::Error::SqliteFailure(code, None).into())
    }
    let found = Database {
        schema: NOTES.schema,
        steps: &[Step {
            before: NOTES.schema,
            run: Run::Rust(corrupt),
        }],
    };
    let error = found.prepare(&noted()).unwrap_err();
    assert!(matches!(error, SchemaError::Database(_)), "{error}");
}
