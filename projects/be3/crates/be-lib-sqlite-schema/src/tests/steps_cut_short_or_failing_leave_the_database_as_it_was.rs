use super::*;

fn panics(_: &Connection) -> Result<(), StepError> {
    panic!("the process ends here")
}

/// Whether the process ends within a step, one fails, leaves rows that name none, or does not
/// arrive at the schema, the build before still opens the database, and a build whose steps are
/// right goes on from there.
#[test]
fn steps_cut_short_or_failing_leave_the_database_as_it_was() {
    let connection = noted();
    let left = dump(&connection);
    let steps = |steps: &'static [Step]| Database {
        schema: PAGES.schema,
        steps,
    };
    let cut = steps(&[
        Step::Sql("ALTER TABLE authors RENAME TO people"),
        Step::Rust(panics),
    ]);
    let prepare = std::panic::AssertUnwindSafe(|| cut.prepare(&connection));
    std::panic::catch_unwind(prepare).unwrap_err();
    assert_eq!(dump(&connection), left);

    for (steps, number) in [
        (
            steps(&[
                Step::Sql("ALTER TABLE authors RENAME TO people"),
                Step::Sql("INSERT INTO nowhere VALUES (1)"),
            ]),
            2,
        ),
        (steps(&[Step::Sql("DELETE FROM authors")]), 1),
        (
            steps(&[Step::Sql("ALTER TABLE authors RENAME TO people")]),
            1,
        ),
    ] {
        let error = steps.prepare(&connection).unwrap_err();
        let SchemaError::Step { number: failed, .. } = &error else {
            panic!("{error}");
        };
        assert_eq!(*failed, number, "{error}");
        assert_eq!(dump(&connection), left);
    }
    NOTES.prepare(&connection).unwrap();
    PAGES.prepare(&connection).unwrap();
}
