use super::*;

#[test]
fn an_enum_says_whether_it_may_grow() {
    for marker in ["frozen", "unfrozen"] {
        one_error(
            lock_of(
                &[(
                    "a.rs",
                    &format!(
                        "#[derive(Schema)] #[schema({marker})] enum Shape {{ Dot, Circle(f64) }}"
                    ),
                )],
                &Lock::default(),
            ),
            "says whether a later build may add variants",
        );
    }
    let closed = "#[derive(Schema)] #[schema(frozen, closed)] enum Shape { Dot, Circle(f64) }";
    assert!(lock_of(&[("a.rs", closed)], &Lock::default()).is_ok());
    let open = "#[derive(Schema)] #[schema(unfrozen)]
        enum Shape { Dot, #[schema(unknown)] Other(UnknownVariant) }";
    let lock = lock_of(&[("a.rs", open)], &Lock::default()).unwrap();
    assert_eq!(ids(&lock, "Shape"), [(1, "Dot".into(), false)]);
    let grows = "#[derive(Schema)] #[schema(unfrozen, grows)] enum Shape { Dot, Circle(f64) }";
    assert!(lock_of(&[("a.rs", grows)], &Lock::default()).is_ok());
    for both in [
        "#[schema(unfrozen, closed)] enum Shape { Dot, #[schema(unknown)] Other(UnknownVariant) }",
        "#[schema(unfrozen, grows)] enum Shape { Dot, #[schema(unknown)] Other(UnknownVariant) }",
        "#[schema(unfrozen, closed, grows)] enum Shape { Dot }",
    ] {
        one_error(
            lock_of(
                &[("a.rs", &format!("#[derive(Schema)] {both}"))],
                &Lock::default(),
            ),
            "an enum is one of",
        );
    }
}
