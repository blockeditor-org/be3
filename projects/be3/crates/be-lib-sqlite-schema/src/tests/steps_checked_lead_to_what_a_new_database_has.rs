use super::*;

#[test]
fn steps_checked_lead_to_what_a_new_database_has() {
    for database in [NOTES, PEOPLE, PAGES] {
        database.check(&[]).unwrap();
    }
    // One leaves an index, the other stops short of the schema.
    let leaving = Database {
        schema: PEOPLE.schema,
        steps: &[Step {
            before: NOTES.schema,
            run: Run::Sql(
                "ALTER TABLE authors RENAME TO people; CREATE INDEX notes_by_author ON notes (author)",
            ),
        }],
    };
    let short = Database {
        schema: PAGES.schema,
        steps: PEOPLE.steps,
    };
    for wrong in [leaving, short] {
        let error = wrong.check(&[]).unwrap_err();
        assert!(
            matches!(error, SchemaError::Step { number: 1, .. }),
            "{error}"
        );
    }
}
